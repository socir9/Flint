from __future__ import annotations

import asyncio
from collections.abc import Iterator
from datetime import UTC, datetime, timedelta
from threading import Event
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from minio.datatypes import Object, Part
from sqlalchemy import func, select
from sqlalchemy.exc import DBAPIError

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import MultipartTransfer, StorageObject
from orbitchat.db.session import Database
from orbitchat.uploads.worker import MultipartWorker
from tests.helpers import authorization
from tests.integration.test_multipart_api import _account, _community, prepare, put

pytestmark = pytest.mark.integration


@pytest.fixture
def multipart_client(integration_settings: Settings) -> Iterator[tuple[TestClient, Settings]]:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    with TestClient(create_app(settings)) as client:
        yield client, settings


async def row_can_lock(database: Database, upload_id: str) -> bool:
    async with database.sessions() as session:
        try:
            upload = await session.get(
                StorageObject, UUID(upload_id), with_for_update={"nowait": True}
            )
            transfer = await session.get(
                MultipartTransfer, UUID(upload_id), with_for_update={"nowait": True}
            )
            assert upload is not None and transfer is not None
        except DBAPIError as exc:
            if getattr(exc.orig, "sqlstate", None) == "55P03":
                return False
            raise
        return True


@pytest.mark.parametrize("transition", ["cancel", "finalize", "revoke", "timeout"])
async def test_multipart_status_releases_locks_and_returns_concurrent_state(
    multipart_client: tuple[TestClient, Settings],
    monkeypatch: pytest.MonkeyPatch,
    transition: str,
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "status.owner")
    member, member_id = _account(client, "status.member")
    server, channel = _community(client, owner, member)
    members = client.get(f"/api/v1/servers/{server}/members", headers=authorization(owner))
    assert members.status_code == 200
    membership_id = next(
        item["id"] for item in members.json()["items"] if item["user"]["id"] == member_id
    )
    data = b"one uploaded part"
    upload_id = prepare(client, member, channel, data)["upload"]["id"]
    control_id = prepare(client, owner, channel, b"control")["upload"]["id"]
    put(client, member, upload_id, 1, data)

    storage = client.app.state.resources.storage
    original = storage.multipart_parts
    entered = Event()
    release = Event()

    async def delayed_parts(key: str, transfer_id: str) -> list[Part]:
        if entered.is_set():
            return await original(key, transfer_id)
        parts = await original(key, transfer_id)
        entered.set()
        if not await asyncio.to_thread(release.wait, 5):
            raise TimeoutError("test storage gate expired")
        if transition == "timeout":
            raise TimeoutError("synthetic S3 timeout")
        return parts

    monkeypatch.setattr(storage, "multipart_parts", delayed_parts)
    headers = authorization(member)
    path = f"/api/v1/uploads/{upload_id}/multipart"
    status = asyncio.create_task(asyncio.to_thread(client.get, path, headers=headers))
    database = Database(settings)
    try:
        try:
            assert await asyncio.to_thread(entered.wait, 3)
            assert await row_can_lock(database, control_id)
            assert await row_can_lock(database, upload_id), "slow S3 held a transfer row lock"
            if transition == "cancel":
                result = await asyncio.to_thread(client.delete, path, headers=headers)
                assert result.status_code == 204
            elif transition == "finalize":
                result = await asyncio.to_thread(client.post, path + "/finalize", headers=headers)
                assert result.status_code == 202
            elif transition == "revoke":
                result = await asyncio.to_thread(
                    client.delete,
                    f"/api/v1/servers/{server}/members/{membership_id}",
                    headers=authorization(owner),
                )
                assert result.status_code == 204
        finally:
            release.set()
            observed = await status
        if transition == "revoke":
            assert observed.status_code == 404
        elif transition == "timeout":
            assert observed.status_code == 503
            assert observed.json()["error"]["code"] == "storage_unavailable"
            retried = client.get(path, headers=headers)
            assert retried.status_code == 200
            assert retried.json()["parts"][0]["number"] == 1
        else:
            assert observed.status_code == 200
            assert (
                observed.json()["transfer_state"]
                == {
                    "cancel": "cancelled",
                    "finalize": "verifying",
                }[transition]
            )
            assert observed.json()["parts"] == []
    finally:
        await database.close()


async def test_cleanup_commits_healthy_object_with_a_permanent_storage_error(
    multipart_client: tuple[TestClient, Settings],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "cleanup.owner")
    member, _ = _account(client, "cleanup.member")
    _, channel = _community(client, owner, member)
    broken_id = prepare(client, owner, channel, b"broken")["upload"]["id"]
    healthy_id = prepare(client, owner, channel, b"healthy")["upload"]["id"]
    put(client, owner, broken_id, 1, b"broken")
    put(client, owner, healthy_id, 1, b"healthy")
    for upload_id in (broken_id, healthy_id):
        response = client.delete(
            f"/api/v1/uploads/{upload_id}/multipart", headers=authorization(owner)
        )
        assert response.status_code == 204

    storage = client.app.state.resources.storage
    database = Database(settings)
    try:
        async with database.sessions() as session:
            broken = await session.get(StorageObject, UUID(broken_id))
            healthy = await session.get(StorageObject, UUID(healthy_id))
            assert broken is not None and healthy is not None
            broken_key, healthy_key = broken.object_key, healthy.object_key
        assert await storage.multipart_sessions(healthy_key)
        original_delete = storage.delete

        async def delete_storage(key: str) -> None:
            await original_delete(key)
            if key == broken_key:
                raise OSError("lost successful delete reply for one synthetic key")
            assert await row_can_lock(database, healthy_id), "cleanup held a row lock during S3 I/O"

        monkeypatch.setattr(storage, "delete", delete_storage)
        worker = MultipartWorker(database, storage, settings)
        assert await worker.cleanup_once(limit=2) == 1
        assert not await storage.multipart_sessions(healthy_key)
        for index in range(2):
            if index:
                assert await worker.cleanup_once(limit=2) == 0
            async with database.sessions() as session:
                healthy = await session.get(StorageObject, UUID(healthy_id))
                broken = await session.get(StorageObject, UUID(broken_id))
                assert healthy is not None and healthy.deleted_at is not None
                assert broken is not None and broken.deleted_at is None
    finally:
        await database.close()


async def test_cancel_does_not_race_in_flight_s3_completion(
    multipart_client: tuple[TestClient, Settings], monkeypatch: pytest.MonkeyPatch
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "fence.owner")
    member, _ = _account(client, "fence.member")
    _, channel = _community(client, owner, member)
    data = b"fenced multipart completion"
    upload_id = prepare(client, owner, channel, data)["upload"]["id"]
    put(client, owner, upload_id, 1, data)
    path = f"/api/v1/uploads/{upload_id}/multipart"
    headers = authorization(owner)
    assert client.post(path + "/finalize", headers=headers).status_code == 202

    storage = client.app.state.resources.storage
    original = storage.complete_multipart
    entered, release = asyncio.Event(), asyncio.Event()

    async def delayed(*args):
        entered.set()
        await asyncio.wait_for(release.wait(), 5)
        return await original(*args)

    monkeypatch.setattr(storage, "complete_multipart", delayed)
    database = Database(settings)
    worker = MultipartWorker(database, storage, settings)
    verification = asyncio.create_task(worker.run_once())
    try:
        try:
            await asyncio.wait_for(entered.wait(), 3)
            assert client.delete(path, headers=headers).status_code == 204
            assert await worker.cleanup_once(limit=1) == 0
        finally:
            release.set()
            await asyncio.wait_for(verification, 5)
        async with database.sessions() as session:
            transfer = await session.get(MultipartTransfer, UUID(upload_id), with_for_update=True)
            assert transfer is not None and transfer.state == "cancelled"
            assert not transfer.completion_pending
            transfer.lease_until = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
        assert await worker.cleanup_once(limit=1) == 1
        async with database.sessions() as session:
            upload = await session.get(StorageObject, UUID(upload_id))
            assert upload is not None and upload.deleted_at is not None
    finally:
        await database.close()


async def test_cleanup_visits_fresh_transfers_even_when_earlier_retries_are_due(
    multipart_client: tuple[TestClient, Settings], monkeypatch: pytest.MonkeyPatch
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "cleanup.fairness.owner")
    member, _ = _account(client, "cleanup.fairness.member")
    _, channel = _community(client, owner, member)
    headers = authorization(owner)
    ids = [
        UUID(prepare(client, owner, channel, value)["upload"]["id"])
        for value in (b"first broken", b"second broken", b"healthy")
    ]
    for upload_id in ids:
        cancelled = client.delete(f"/api/v1/uploads/{upload_id}/multipart", headers=headers)
        assert cancelled.status_code == 204

    storage = client.app.state.resources.storage
    database = Database(settings)
    try:
        keys = []
        async with database.sessions() as session:
            for upload_id in ids:
                row = await session.get(StorageObject, upload_id)
                assert row is not None
                keys.append(row.object_key)

        attempted: list[str] = []
        original_delete = storage.delete

        async def delete(key: str) -> None:
            attempted.append(key)
            if key != keys[-1]:
                await asyncio.sleep(0.06)
                raise OSError("temporary storage failure for an isolated fixture")
            await original_delete(key)

        monkeypatch.setattr("orbitchat.uploads.worker.CLEANUP_BACKOFF_SECONDS", 0.01)
        monkeypatch.setattr(storage, "delete", delete)
        worker = MultipartWorker(database, storage, settings)
        assert await worker.cleanup_once(limit=6) == 1, attempted
        assert attempted == keys
    finally:
        await database.close()


async def test_cleanup_cooperates_across_workers_and_persists_capped_backoff(
    multipart_client: tuple[TestClient, Settings], monkeypatch: pytest.MonkeyPatch
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "cleanup.backoff.owner")
    member, _ = _account(client, "cleanup.backoff.member")
    _, channel = _community(client, owner, member)
    headers = authorization(owner)
    broken = UUID(prepare(client, owner, channel, b"broken")["upload"]["id"])
    healthy = UUID(prepare(client, owner, channel, b"healthy")["upload"]["id"])
    for upload_id in (broken, healthy):
        cancelled = client.delete(f"/api/v1/uploads/{upload_id}/multipart", headers=headers)
        assert cancelled.status_code == 204

    database = Database(settings)
    storage = client.app.state.resources.storage
    entered, release = asyncio.Event(), asyncio.Event()
    try:
        async with database.sessions() as session:
            row = await session.get(StorageObject, broken)
            assert row is not None
            broken_key = row.object_key
        original_delete = storage.delete

        async def delete(key: str) -> None:
            if key == broken_key:
                entered.set()
                await asyncio.wait_for(release.wait(), 5)
                raise OSError("temporary storage failure for an isolated fixture")
            await original_delete(key)

        monkeypatch.setattr(storage, "delete", delete)
        first = asyncio.create_task(MultipartWorker(database, storage, settings).cleanup_once())
        try:
            await asyncio.wait_for(entered.wait(), 5)
            assert await MultipartWorker(database, storage, settings).cleanup_once(limit=1) == 1
        finally:
            release.set()
            assert await asyncio.wait_for(first, 5) == 0

        delays = (5, 10, 20, 40, 80, 160, 300, 300)
        for failures, delay in enumerate(delays, start=1):
            async with database.sessions() as session, session.begin():
                now = await session.scalar(select(func.clock_timestamp()))
                transfer = await session.get(MultipartTransfer, broken, with_for_update=True)
                assert isinstance(now, datetime)
                assert transfer is not None and transfer.retry_at is not None
                assert transfer.cleanup_failures == min(failures, 7)
                assert delay - 3 < (transfer.retry_at - now).total_seconds() <= delay
                if failures != len(delays):
                    transfer.retry_at = now - timedelta(seconds=1)
            if failures != len(delays):
                assert await MultipartWorker(database, storage, settings).cleanup_once(limit=1) == 0
    finally:
        await database.close()


async def test_cleanup_reconciles_completion_settling_after_lease_and_first_delete(
    multipart_client: tuple[TestClient, Settings], monkeypatch: pytest.MonkeyPatch
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "late.complete.owner")
    member, _ = _account(client, "late.complete.member")
    _, channel = _community(client, owner, member)
    data = b"controlled completion after an expired database lease"
    upload_id = UUID(prepare(client, owner, channel, data)["upload"]["id"])
    put(client, owner, str(upload_id), 1, data)
    path = f"/api/v1/uploads/{upload_id}/multipart"
    headers = authorization(owner)
    assert client.post(path + "/finalize", headers=headers).status_code == 202

    storage = client.app.state.resources.storage
    entered, release = asyncio.Event(), asyncio.Event()
    remote_object_exists = False
    original_delete = storage.delete
    original_stat = storage.stat

    async def delayed_completion(*args) -> None:
        nonlocal remote_object_exists
        entered.set()
        await asyncio.wait_for(release.wait(), 10)
        remote_object_exists = True

    async def delete(key: str) -> None:
        nonlocal remote_object_exists
        await original_delete(key)
        remote_object_exists = False

    stat_attempts = 0

    async def stat(key: str) -> Object:
        nonlocal stat_attempts
        stat_attempts += 1
        if not remote_object_exists:
            return await original_stat(key)
        return Object(bucket_name="orbitchat", object_name=key)

    monkeypatch.setattr(storage, "complete_multipart", delayed_completion)
    monkeypatch.setattr(storage, "delete", delete)
    monkeypatch.setattr(storage, "stat", stat)
    database = Database(settings)
    verification = asyncio.create_task(MultipartWorker(database, storage, settings).run_once())
    try:
        try:
            await asyncio.wait_for(entered.wait(), 5)
            assert client.delete(path, headers=headers).status_code == 204
            worker = MultipartWorker(database, storage, settings)
            assert await worker.cleanup_once(limit=1) == 0
            async with database.sessions() as session, session.begin():
                transfer = await session.get(MultipartTransfer, upload_id, with_for_update=True)
                assert transfer is not None
                transfer.lease_until = datetime.now(UTC) - timedelta(seconds=1)
            assert await worker.cleanup_once(limit=1) == 1
            assert not remote_object_exists
            async with database.sessions() as session, session.begin():
                transfer = await session.get(MultipartTransfer, upload_id, with_for_update=True)
                assert transfer is not None and transfer.completion_pending
                assert transfer.retry_at is not None and transfer.retry_at > datetime.now(UTC)
                transfer.retry_at = datetime.now(UTC) - timedelta(seconds=1)
            # A negative HEAD after the first delete does not settle the old request.
            assert await worker.cleanup_once(limit=1) == 0
            assert stat_attempts == 1
        finally:
            release.set()
            await asyncio.wait_for(verification, 5)

        assert remote_object_exists
        async with database.sessions() as session, session.begin():
            transfer = await session.get(MultipartTransfer, upload_id, with_for_update=True)
            assert transfer is not None and transfer.state == "cancelled"
            transfer.retry_at = datetime.now(UTC) - timedelta(seconds=1)
        # A fresh worker has no process-local knowledge of the previous verification.
        recovered = MultipartWorker(database, storage, settings)
        assert await recovered.cleanup_once(limit=2) == 0
        assert not remote_object_exists
        assert stat_attempts == 2
    finally:
        await database.close()


async def test_part_signing_releases_locks_and_rechecks_cancelled_transfer(
    multipart_client: tuple[TestClient, Settings], monkeypatch: pytest.MonkeyPatch
) -> None:
    client, settings = multipart_client
    owner, _ = _account(client, "signed.owner")
    member, _ = _account(client, "signed.member")
    _, channel = _community(client, owner, member)
    identifier = prepare(client, owner, channel, b"presigned fixture")["upload"]["id"]
    path = f"/api/v1/uploads/{identifier}/multipart"
    headers = authorization(owner)
    storage = client.app.state.resources.storage
    original = storage.part_url
    entered, release = Event(), Event()

    async def delayed(*args):
        entered.set()
        if not await asyncio.to_thread(release.wait, 5):
            raise TimeoutError("test signing gate expired")
        return await original(*args)

    monkeypatch.setattr(storage, "part_url", delayed)
    signing = asyncio.create_task(
        asyncio.to_thread(client.post, path + "/parts", headers=headers, json={"numbers": [1]})
    )
    database = Database(settings)
    try:
        try:
            assert await asyncio.to_thread(entered.wait, 3)
            assert await row_can_lock(database, identifier)
            assert client.delete(path, headers=headers).status_code == 204
        finally:
            release.set()
            observed = await asyncio.wait_for(signing, 5)
        assert observed.status_code == 409
        assert observed.json()["error"]["code"] == "multipart_not_uploading"
    finally:
        await database.close()
