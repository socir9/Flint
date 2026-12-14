"""Recover a cancelled transfer on the same schema after a refused rollback."""

import io
from datetime import UTC, datetime, timedelta
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from minio.error import S3Error

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import MultipartTransfer, StorageObject
from orbitchat.db.session import Database
from orbitchat.uploads.worker import MultipartWorker
from tests.helpers import authorization
from tests.integration.test_empty_attachment_migration import migrate
from tests.integration.test_multipart_api import _account, _community, prepare, put

pytestmark = pytest.mark.integration


class InterruptedAfterDelete(Exception):
    """Simulate a worker disappearing before its SQL acknowledgement."""


async def test_forward_recovery_after_interrupted_reconciliation(
    integration_settings: Settings, monkeypatch: pytest.MonkeyPatch
) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    healthy = b"control attachment with independent lifetime"
    cancelled = b"late completion fixture"
    database = Database(settings)
    try:
        with TestClient(create_app(settings)) as client:
            owner, _ = _account(client, "recovery.owner")
            member, _ = _account(client, "recovery.member")
            _, channel = _community(client, owner, member)
            storage = client.app.state.resources.storage
            worker = MultipartWorker(database, storage, settings)

            def submit(data: bytes) -> str:
                identifier = prepare(client, owner, channel, data)["upload"]["id"]
                put(client, owner, identifier, 1, data)
                response = client.post(
                    f"/api/v1/uploads/{identifier}/multipart/finalize",
                    headers=authorization(owner),
                )
                assert response.status_code == 202
                return identifier

            control = submit(healthy)
            assert await worker.run_once()
            message = client.post(
                f"/api/v1/channels/{channel}/messages",
                headers={**authorization(owner), "Idempotency-Key": "recovery-fixture"},
                json={"attachment_ids": [control]},
            )
            assert message.status_code == 201
            target = UUID(submit(cancelled))
            complete = storage.complete_multipart

            async def lose_reply(*args: object) -> None:
                await complete(*args)
                raise TimeoutError("completion reply lost")

            with monkeypatch.context() as patch:
                patch.setattr(storage, "complete_multipart", lose_reply)
                assert await worker.run_once()
            async with database.sessions() as session:
                upload = await session.get(StorageObject, target)
                assert upload is not None
                key = upload.object_key
            assert (await storage.stat(key)).size == len(cancelled)
            path = f"/api/v1/uploads/{target}"
            assert (
                client.delete(f"{path}/multipart", headers=authorization(owner)).status_code == 204
            )
            assert await worker.cleanup_once(limit=1) == 1
            with pytest.raises(S3Error) as gone:
                await storage.stat(key)
            assert gone.value.code in {"NoSuchKey", "NoSuchObject"}

        assert await migrate("20261211_0018", "downgrade") == 1
        assert await database.migration_heads() == frozenset({"20261211_0019"})

        # Alembic commits each successful downgrade before the 0019 guard trips.
        # Restore the schema required by this binary before resuming the service.
        assert await migrate("head", "upgrade") == 0

        # A separate PUT models the visible effect of an earlier remote request.
        with TestClient(create_app(settings)) as recovering:
            storage = recovering.app.state.resources.storage
            await storage.put_file(
                key, io.BytesIO(cancelled), len(cancelled), "application/octet-stream"
            )
            assert (await storage.stat(key)).size == len(cancelled)
            async with database.sessions() as session, session.begin():
                transfer = await session.get(MultipartTransfer, target, with_for_update=True)
                assert transfer is not None and transfer.completion_pending
                transfer.retry_at = datetime.now(UTC) - timedelta(seconds=1)
            delete = storage.delete

            async def interrupt_after_delete(object_key: str) -> None:
                assert object_key == key
                await delete(object_key)
                raise InterruptedAfterDelete

            with monkeypatch.context() as patch:
                patch.setattr(storage, "delete", interrupt_after_delete)
                with pytest.raises(InterruptedAfterDelete):
                    await MultipartWorker(database, storage, settings).cleanup_once(limit=1)
            with pytest.raises(S3Error) as removed:
                await storage.stat(key)
            assert removed.value.code in {"NoSuchKey", "NoSuchObject"}

        await database.close()
        database = Database(settings)
        with TestClient(create_app(settings)) as restarted:
            assert restarted.get("/health/ready").status_code == 200
            storage = restarted.app.state.resources.storage
            worker = MultipartWorker(database, storage, settings)
            assert await worker.cleanup_once(limit=1) == 0
            async with database.sessions() as session, session.begin():
                transfer = await session.get(MultipartTransfer, target, with_for_update=True)
                assert transfer is not None and transfer.completion_pending
                assert transfer.lease_token is not None
                # Advance only this fixture's lease so the next process can reclaim it.
                transfer.lease_until = datetime.now(UTC) - timedelta(seconds=1)
            await worker.cleanup_once(limit=1)
            async with database.sessions() as session:
                transfer = await session.get(MultipartTransfer, target)
                assert transfer is not None and transfer.state == "cancelled"
                assert transfer.completion_pending and transfer.lease_token is None
                assert transfer.retry_at is not None and transfer.retry_at > datetime.now(UTC)
            assert restarted.get(f"{path}/content", headers=authorization(owner)).status_code == 404
            intact = restarted.get(
                f"/api/v1/uploads/{control}/content", headers=authorization(member)
            )
            assert intact.status_code == 200 and intact.content == healthy
    finally:
        await database.close()
