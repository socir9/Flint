from __future__ import annotations

import asyncio
import hashlib
import tempfile
from datetime import UTC, datetime, timedelta
from typing import Any
from uuid import UUID

import httpx2
import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import OutboxEvent, StorageObject
from orbitchat.db.session import Database
from orbitchat.uploads.scanner import ClamAVScanner, ScanLimitExceeded, ScanResult, ScanStatus
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community, _prepare, _storage_key, _upload

pytestmark = pytest.mark.integration


def test_large_upload_above_previous_caps_streams_end_to_end(api_client: TestClient) -> None:
    token, _ = _account(api_client, "large.owner")
    member, _ = _account(api_client, "large.member")
    _, channel = _community(api_client, token, member)
    size = 101 * 1024 * 1024 + 17
    digest = hashlib.sha256()
    with tempfile.TemporaryFile("w+b") as source:
        remaining = size
        while remaining:
            chunk = b"a" * min(64 * 1024, remaining)
            source.write(chunk)
            digest.update(chunk)
            remaining -= len(chunk)
        prepared = _prepare(
            api_client,
            token,
            channel,
            b"",
            filename="large.txt",
            content_type="text/plain",
            size=size,
            checksum=digest.hexdigest(),
        )
        assert prepared.status_code == 201, prepared.text
        metadata = prepared.json()
        source.seek(0)
        with httpx2.Client(trust_env=False, timeout=120) as client:
            uploaded = client.post(
                metadata["upload_url"],
                data=metadata["upload_fields"],
                files={"file": ("large.txt", source, "text/plain")},
            )
            assert uploaded.status_code in {200, 204}, uploaded.text
        completed = api_client.post(
            f"/api/v1/uploads/{metadata['id']}/complete", headers=authorization(token), json={}
        )
        assert completed.status_code == 200, completed.text
        assert completed.json()["actual_size"] == size
        assert completed.json()["checksum_sha256"] == digest.hexdigest()
        assert completed.json()["state"] == "ready"


async def test_scanned_snapshot_is_immutable_under_presigned_post_replay(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, _ = _account(api_client, "replay.owner")
    member, _ = _account(api_client, "replay.member")
    _, channel = _community(api_client, token, member)
    original = b"verified original attachment"
    replacement = b"x" * len(original)
    prepared = _prepare(
        api_client, token, channel, original, filename="private.txt", content_type="text/plain"
    ).json()
    assert _upload(prepared, original, "private.txt", "text/plain") in {200, 204}
    original_key = await _storage_key(integration_settings, prepared["id"])
    resources = api_client.app.state.resources
    prior = resources.scanner

    class ReplayingScanner:
        async def ping(self) -> None:
            return None

        async def scan(self, source: Any) -> ScanResult:
            source.seek(0)
            assert source.read() == original  # deliberately tiny test fixture
            assert await asyncio.to_thread(
                _upload, prepared, replacement, "private.txt", "text/plain"
            ) in {200, 204}
            return ScanResult(ScanStatus.CLEAN, "test_clean")

    resources.scanner = ReplayingScanner()
    try:
        completed = api_client.post(
            f"/api/v1/uploads/{prepared['id']}/complete", headers=authorization(token), json={}
        )
        assert completed.status_code == 200, completed.text
    finally:
        resources.scanner = prior
    verified_key = await _storage_key(integration_settings, prepared["id"])
    assert verified_key != original_key and verified_key.startswith("verified/")
    assert _upload(prepared, replacement, "private.txt", "text/plain") in {200, 204}
    result = api_client.get(completed.json()["download_path"], headers=authorization(token))
    assert result.content == original
    assert hashlib.sha256(result.content).hexdigest() == completed.json()["checksum_sha256"]


def test_scanner_capacity_failure_keeps_upload_quarantined(api_client: TestClient) -> None:
    token, _ = _account(api_client, "scanner.owner")
    member, _ = _account(api_client, "scanner.member")
    _, channel = _community(api_client, token, member)
    prepared = _prepare(
        api_client, token, channel, b"limited", filename="limited.txt", content_type="text/plain"
    ).json()
    assert _upload(prepared, b"limited", "limited.txt", "text/plain") in {200, 204}
    resources = api_client.app.state.resources
    prior = resources.scanner

    class LimitedScanner:
        async def scan(self, _source: Any) -> ScanResult:
            raise ScanLimitExceeded("provider capacity")

    resources.scanner = LimitedScanner()
    try:
        result = api_client.post(
            f"/api/v1/uploads/{prepared['id']}/complete", headers=authorization(token), json={}
        )
        assert result.status_code == 503
        assert result.json()["error"]["code"] == "scanner_limit_exceeded"
        metadata = api_client.get(f"/api/v1/uploads/{prepared['id']}", headers=authorization(token))
        assert metadata.json()["state"] == "quarantined"
        assert (
            api_client.get(
                f"/api/v1/uploads/{prepared['id']}/content", headers=authorization(token)
            ).status_code
            == 404
        )
    finally:
        resources.scanner = prior


async def test_completion_grace_does_not_renew_post_authorization(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, _ = _account(api_client, "grace.owner")
    member, _ = _account(api_client, "grace.member")
    _, channel = _community(api_client, token, member)
    data = b"upload completed after authorization expired"
    prepared = _prepare(
        api_client, token, channel, data, filename="late.txt", content_type="text/plain"
    ).json()
    assert _upload(prepared, data, "late.txt", "text/plain") in {200, 204}
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            row = await session.get(StorageObject, UUID(prepared["id"]))
            assert row is not None
            row.expires_at = datetime.now(UTC) - timedelta(seconds=5)
            row.created_at = row.expires_at - timedelta(seconds=1)
            await session.commit()
        result = api_client.post(
            f"/api/v1/uploads/{prepared['id']}/complete", headers=authorization(token), json={}
        )
        assert result.status_code == 200, result.text
        assert result.json()["state"] == "ready"
    finally:
        await database.close()


def test_attachments_ignore_legacy_per_file_and_aggregate_caps(
    integration_settings: Settings,
) -> None:
    settings = integration_settings.model_copy(
        update={
            "upload_max_bytes": 4,
            "user_storage_quota_bytes": 4,
            "server_storage_quota_bytes": 4,
        }
    )
    with TestClient(create_app(settings)) as client:
        token, _ = _account(client, "policy.owner")
        member, _ = _account(client, "policy.member")
        _, channel = _community(client, token, member)
        result = _prepare(
            client, token, channel, b"12345", filename="policy.txt", content_type="text/plain"
        )
        assert result.status_code == 201
        assert result.json()["expected_size"] == 5


async def test_approved_size_exception_is_visible_to_sender_recipient_and_realtime(
    integration_settings: Settings,
) -> None:
    settings = integration_settings.model_copy(update={"allow_unscanned_large_uploads": True})
    with TestClient(create_app(settings)) as client:
        token, _ = _account(client, "unscanned.owner")
        member, member_id = _account(client, "unscanned.member")
        _, channel = _community(client, token, member)
        data = b"larger than this test scanner capability"
        prepared = _prepare(
            client, token, channel, data, filename="large.txt", content_type="text/plain"
        ).json()
        assert _upload(prepared, data, "large.txt", "text/plain") in {200, 204}
        resources = client.app.state.resources
        resources.scanner = ClamAVScanner(
            "unreachable.invalid", 3310, 1, capacity_bytes=4, limits_verified=True
        )
        completed = client.post(
            f"/api/v1/uploads/{prepared['id']}/complete", headers=authorization(token), json={}
        )
        assert completed.status_code == 200, completed.text
        assert completed.json()["scan_status"] == "not_scanned_size"
        created = client.post(
            f"/api/v1/channels/{channel}/messages",
            headers={**authorization(token), "Idempotency-Key": "unscanned-size-message"},
            json={"attachment_ids": [prepared["id"]]},
        )
        assert created.status_code == 201, created.text
        assert created.json()["attachments"][0]["scan_status"] == "not_scanned_size"
        metadata = client.get(f"/api/v1/uploads/{prepared['id']}", headers=authorization(member))
        assert metadata.json()["scan_status"] == "not_scanned_size"
        assert (
            client.get(completed.json()["download_path"], headers=authorization(member)).content
            == data
        )
        database = Database(settings)
        try:
            async with database.sessions() as session:
                events = (
                    await session.scalars(
                        select(OutboxEvent).where(
                            OutboxEvent.recipient_user_id == UUID(member_id),
                            OutboxEvent.event_type == "message.created",
                        )
                    )
                ).all()
                attachment_events = [
                    event
                    for event in events
                    if event.data.get("message", {}).get("id") == created.json()["id"]
                ]
                assert attachment_events
                assert all(
                    event.data["message"]["attachments"][0]["scan_status"] == "not_scanned_size"
                    for event in attachment_events
                )
        finally:
            await database.close()

        # Explicit size policy never turns an unknown scanner failure into an exception.
        second = _prepare(
            client, token, channel, b"outage", filename="outage.txt", content_type="text/plain"
        ).json()
        assert _upload(second, b"outage", "outage.txt", "text/plain") in {200, 204}

        class OfflineScanner:
            async def scan(self, _source: Any) -> ScanResult:
                raise ConnectionError("scanner transport offline")

        resources.scanner = OfflineScanner()
        failed = client.post(
            f"/api/v1/uploads/{second['id']}/complete", headers=authorization(token), json={}
        )
        assert failed.status_code == 503
        assert failed.json()["error"]["code"] == "scanner_unavailable"

        # Profiles do not carry the recipient warning: the exception is never applied
        # to avatars even though their historical compressed-byte cap is gone.
        from tests.integration.test_uploads_api import PNG_1X1

        avatar = _prepare(
            client,
            token,
            None,
            PNG_1X1,
            filename="avatar.png",
            content_type="image/png",
            purpose="avatar",
        ).json()
        assert _upload(avatar, PNG_1X1, "avatar.png", "image/png") in {200, 204}
        resources.scanner = ClamAVScanner(
            "unreachable.invalid", 3310, 1, capacity_bytes=4, limits_verified=True
        )
        avatar_result = client.post(
            f"/api/v1/uploads/{avatar['id']}/complete", headers=authorization(token), json={}
        )
        assert avatar_result.status_code == 503
        assert avatar_result.json()["error"]["code"] == "scanner_limit_exceeded"


def test_spooling_and_download_read_without_holding_database_connection(
    api_client: TestClient,
) -> None:
    token, _ = _account(api_client, "pool.owner")
    member, _ = _account(api_client, "pool.member")
    _, channel = _community(api_client, token, member)
    data = b"pool capacity remains available while streaming"
    prepared = _prepare(
        api_client, token, channel, data, filename="pool.txt", content_type="text/plain"
    ).json()
    assert _upload(prepared, data, "pool.txt", "text/plain") in {200, 204}
    resources = api_client.app.state.resources
    prior = resources.storage
    observed: list[int] = []

    class Response:
        def __init__(self, delegate: Any) -> None:
            self.delegate = delegate

        def read(self, amount: int | None = None) -> bytes:
            checked_out = resources.database.engine.pool.checkedout()
            observed.append(checked_out)
            assert checked_out == 0
            return self.delegate.read(amount)

        def close(self) -> None:
            self.delegate.close()

        def release_conn(self) -> None:
            self.delegate.release_conn()

    class Storage:
        def __getattr__(self, name: str) -> Any:
            return getattr(prior, name)

        async def get(self, object_key: str) -> Response:
            return Response(await prior.get(object_key))

    resources.storage = Storage()
    try:
        result = api_client.post(
            f"/api/v1/uploads/{prepared['id']}/complete", headers=authorization(token), json={}
        )
        assert result.status_code == 200, result.text
        downloaded = api_client.get(result.json()["download_path"], headers=authorization(token))
        assert downloaded.content == data
    finally:
        resources.storage = prior
    assert len(observed) >= 4 and set(observed) == {0}
