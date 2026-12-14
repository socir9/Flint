from __future__ import annotations

import base64
import hashlib
from datetime import UTC, datetime, timedelta
from unittest.mock import AsyncMock, patch
from uuid import UUID, uuid4

import httpx2
import pytest
from fastapi.testclient import TestClient
from minio.error import S3Error
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import MultipartTransfer, StorageObject
from orbitchat.db.session import Database
from orbitchat.uploads.worker import MultipartWorker
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community

pytestmark = pytest.mark.integration
PART = 5 * 1024 * 1024


def prepare(client: TestClient, token: str, channel: str, data: bytes, **extra: object) -> dict:
    response = client.post(
        "/api/v1/uploads/multipart",
        headers=authorization(token),
        json={
            "filename": "large.bin",
            "content_type": "application/octet-stream",
            "purpose": "attachment",
            "size": len(data),
            "checksum_sha256": hashlib.sha256(data).hexdigest(),
            "channel_id": channel,
            "client_nonce": str(uuid4()),
            "part_size": PART,
            **extra,
        },
    )
    assert response.status_code == 201, response.text
    return response.json()


def put(client: TestClient, token: str, upload: str, number: int, data: bytes) -> str:
    signed = client.post(
        f"/api/v1/uploads/{upload}/multipart/parts",
        headers=authorization(token),
        json={"numbers": [number]},
    )
    assert signed.status_code == 200, signed.text
    url = signed.json()[0]["url"]
    with httpx2.Client(trust_env=False) as http:
        result = http.put(
            url,
            content=data,
            headers={
                "Content-MD5": base64.b64encode(
                    hashlib.md5(data, usedforsecurity=False).digest()
                ).decode()
            },
        )
    assert result.status_code == 200, result.text
    assert result.headers["etag"].strip('"') == hashlib.md5(data, usedforsecurity=False).hexdigest()
    return url


async def run_worker(client: TestClient, settings: Settings) -> bool:
    database = Database(settings)
    try:
        worker = MultipartWorker(database, client.app.state.resources.storage, settings)
        return await worker.run_once()
    finally:
        await database.close()


@pytest.mark.parametrize(
    "data", [b"", b"small", b"a" * PART + b"tail"], ids=["empty", "small", "two-parts"]
)
async def test_real_multipart_resume_finalize_and_immutable_range(
    integration_settings: Settings,
    data: bytes,
) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "multipart.owner")
        member, _ = _account(client, "multipart.member")
        _, channel = _community(client, owner, member)
        nonce = str(uuid4())
        prepared = prepare(client, owner, channel, data, client_nonce=nonce)
        upload = prepared["upload"]["id"]
        assert prepare(client, owner, channel, data, client_nonce=nonce)["upload"]["id"] == upload
        assert (
            client.post(
                f"/api/v1/uploads/{upload}/complete", headers=authorization(owner), json={}
            ).status_code
            == 409
        )
        assert (
            client.get(
                f"/api/v1/uploads/{upload}/multipart", headers=authorization(member)
            ).status_code
            == 404
        )
        old_url = put(client, owner, upload, 1, data[:PART])
        # Restart-style re-query: persisted server parts, no stored client credentials.
        saved = client.get(
            f"/api/v1/uploads/{upload}/multipart", headers=authorization(owner)
        ).json()
        assert saved["parts"][0]["number"] == 1
        if len(data) > PART:
            put(client, owner, upload, 2, data[PART:])
        # Idempotent part overwrite/retry before finalization.
        put(client, owner, upload, 1, data[:PART])
        for _ in range(2):
            result = client.post(
                f"/api/v1/uploads/{upload}/multipart/finalize", headers=authorization(owner)
            )
            assert result.status_code == 202 and result.json()["transfer_state"] == "verifying"
        assert (
            client.get(
                f"/api/v1/uploads/{upload}/content", headers=authorization(owner)
            ).status_code
            == 404
        )
        assert await run_worker(client, settings)
        ready = client.get(
            f"/api/v1/uploads/{upload}/multipart", headers=authorization(owner)
        ).json()
        assert (
            ready["transfer_state"] == "ready" and ready["upload"]["scan_status"] == "not_scanned"
        )
        assert ready["upload"]["checksum_sha256"] == hashlib.sha256(data).hexdigest()
        with httpx2.Client(trust_env=False) as http:
            assert http.put(old_url, content=data[:PART]).status_code == 404
        message = client.post(
            f"/api/v1/channels/{channel}/messages",
            headers={**authorization(owner), "Idempotency-Key": "multipart-message"},
            json={"attachment_ids": [upload]},
        )
        assert message.status_code == 201, message.text
        content = client.get(f"/api/v1/uploads/{upload}/content", headers=authorization(member))
        assert content.content == data
        if data:
            ranged = client.get(
                f"/api/v1/uploads/{upload}/content",
                headers={**authorization(member), "Range": "bytes=1-3"},
            )
            assert ranged.status_code == 206 and ranged.content == data[1:4]


@pytest.mark.parametrize("case", ["checksum", "size", "missing"])
async def test_multipart_validation_never_publishes(
    integration_settings: Settings, case: str
) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "invalid.owner")
        member, _ = _account(client, "invalid.member")
        _, channel = _community(client, owner, member)
        prepared = prepare(
            client,
            owner,
            channel,
            b"expected",
            checksum_sha256="0" * 64
            if case == "checksum"
            else hashlib.sha256(b"expected").hexdigest(),
        )
        upload = prepared["upload"]["id"]
        if case != "missing":
            put(client, owner, upload, 1, b"wrong-length" if case == "size" else b"expected")
        assert (
            client.post(
                f"/api/v1/uploads/{upload}/multipart/finalize", headers=authorization(owner)
            ).status_code
            == 202
        )
        assert await run_worker(client, settings)
        result = client.get(
            f"/api/v1/uploads/{upload}/multipart", headers=authorization(owner)
        ).json()
        assert result["transfer_state"] == "failed"
        assert result["error_code"] in {
            "checksum_mismatch",
            "size_mismatch",
            "multipart_incomplete",
        }
        assert (
            client.get(
                f"/api/v1/uploads/{upload}/content", headers=authorization(owner)
            ).status_code
            == 404
        )


async def test_worker_crash_retry_budget_and_cleanup(integration_settings: Settings) -> None:
    settings = integration_settings.model_copy(
        update={"malware_scanner_mode": "disabled", "multipart_verification_concurrency": 1}
    )
    database = Database(settings)
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "recovery.owner")
        member, _ = _account(client, "recovery.member")
        _, channel = _community(client, owner, member)
        upload = prepare(client, owner, channel, b"restart")["upload"]["id"]
        put(client, owner, upload, 1, b"restart")
        client.post(f"/api/v1/uploads/{upload}/multipart/finalize", headers=authorization(owner))
        worker = MultipartWorker(database, client.app.state.resources.storage, settings)
        claimed = await worker.claim()
        assert claimed is not None
        assert await worker.claim() is None  # second instance respects shared budget
        stored, transfer, _token = claimed
        parts = await worker.storage.multipart_parts(stored.object_key, transfer.storage_upload_id)
        await worker.storage.complete_multipart(
            stored.object_key, transfer.storage_upload_id, parts
        )
        # Crash after storage complete, before DB commit; expired lease is recoverable.
        async with database.sessions() as session:
            current = await session.get(MultipartTransfer, UUID(upload))
            assert current is not None
            current.lease_until = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
        assert await worker.run_once()
        assert (
            client.get(f"/api/v1/uploads/{upload}/multipart", headers=authorization(owner)).json()[
                "transfer_state"
            ]
            == "ready"
        )
        cancelled = prepare(client, owner, channel, b"cancel")["upload"]["id"]
        put(client, owner, cancelled, 1, b"cancel")
        assert (
            client.delete(
                f"/api/v1/uploads/{cancelled}/multipart", headers=authorization(owner)
            ).status_code
            == 204
        )
        assert await worker.cleanup_once() == 1
        assert await worker.cleanup_once() == 0
        assert (
            client.get(f"/api/v1/uploads/{upload}/content", headers=authorization(owner)).content
            == b"restart"
        )
        retry = prepare(client, owner, channel, b"retry")["upload"]["id"]
        put(client, owner, retry, 1, b"retry")
        client.post(f"/api/v1/uploads/{retry}/multipart/finalize", headers=authorization(owner))
        with patch.object(
            worker.storage, "multipart_parts", AsyncMock(side_effect=OSError("offline"))
        ):
            assert await worker.run_once()
        async with database.sessions() as session:
            current = await session.get(MultipartTransfer, UUID(retry))
            assert current is not None and current.state == "verifying"
            current.retry_at = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
        assert await worker.run_once()
        # A ready multipart object marked DELETED by message deletion must be
        # retried even after the old physical-delete boundary crashed.
        async with database.sessions() as session:
            from orbitchat.db.models import UploadState

            stored = await session.get(StorageObject, UUID(retry))
            assert stored is not None
            stored.state = UploadState.DELETED
            await session.commit()
        assert await worker.cleanup_once() == 1
        assert (
            client.get(f"/api/v1/uploads/{retry}/content", headers=authorization(owner)).status_code
            == 404
        )
    await database.close()


async def test_large_metadata_and_retention(integration_settings: Settings) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    database = Database(settings)
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "large.owner")
        member, _ = _account(client, "large.member")
        _, channel = _community(client, owner, member)
        for size in (2**32 + 1, 10 * 10**9, 50 * 10**9, 100 * 10**9, 5 * 1024**4):
            item = prepare(client, owner, channel, b"", size=size)
            assert item["upload"]["expected_size"] == size and item["part_count"] <= 10000
        upload = prepare(client, owner, channel, b"active")["upload"]["id"]
        worker = MultipartWorker(database, client.app.state.resources.storage, settings)
        assert await worker.cleanup_once() == 0
        async with database.sessions() as session:
            stored = await session.get(StorageObject, UUID(upload))
            assert stored is not None
            stored.created_at = datetime.now(UTC) - timedelta(days=9)
            stored.expires_at = datetime.now(UTC) - timedelta(days=1)
            await session.commit()
        assert (
            client.post(
                f"/api/v1/uploads/{upload}/multipart/parts",
                headers=authorization(owner),
                json={"numbers": [1]},
            ).status_code
            == 410
        )
        assert await worker.cleanup_once() == 1
    await database.close()


async def test_expired_part_signature_is_rejected_and_renewed(
    integration_settings: Settings,
) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    database = Database(settings)
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "signature.owner")
        member, _ = _account(client, "signature.member")
        _, channel = _community(client, owner, member)
        upload = prepare(client, owner, channel, b"signature")["upload"]["id"]
        async with database.sessions() as session:
            stored = await session.get(StorageObject, UUID(upload))
            transfer = await session.get(MultipartTransfer, UUID(upload))
            assert stored is not None and transfer is not None
            expired = client.app.state.resources.storage.public_client.get_presigned_url(
                "PUT",
                settings.minio_bucket,
                stored.object_key,
                expires=timedelta(seconds=60),
                request_date=datetime.now(UTC) - timedelta(minutes=5),
                extra_query_params={"uploadId": transfer.storage_upload_id, "partNumber": "1"},
            )
        with httpx2.Client(trust_env=False) as http:
            assert http.put(expired, content=b"signature").status_code == 403
        put(client, owner, upload, 1, b"signature")
        status = client.get(
            f"/api/v1/uploads/{upload}/multipart", headers=authorization(owner)
        ).json()
        assert status["parts"][0]["size"] == 9
    await database.close()


async def test_creation_intent_recovers_s3_success_with_lost_reply(
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    database = Database(settings)
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "intent.owner")
        member, _ = _account(client, "intent.member")
        _, channel = _community(client, owner, member)
        nonce = str(uuid4())
        storage = client.app.state.resources.storage
        create = storage.create_multipart
        created = []

        async def lost_reply(key: str) -> str:
            created.append(await create(key))
            raise OSError("owned lost S3 initialization reply")

        payload = {
            "filename": "intent.bin",
            "content_type": "application/octet-stream",
            "purpose": "attachment",
            "size": 6,
            "checksum_sha256": hashlib.sha256(b"intent").hexdigest(),
            "channel_id": channel,
            "client_nonce": nonce,
        }
        monkeypatch.setattr(storage, "create_multipart", lost_reply)
        assert (
            client.post(
                "/api/v1/uploads/multipart", headers=authorization(owner), json=payload
            ).status_code
            == 503
        )
        async with database.sessions() as session:
            intent = await session.scalar(
                select(MultipartTransfer).where(MultipartTransfer.client_nonce == UUID(nonce))
            )
            assert intent is not None and intent.storage_upload_id == ""
            upload_id = intent.upload_id
            stored = await session.get(StorageObject, upload_id)
            assert stored is not None
            key = stored.object_key
        unexpected = AsyncMock(side_effect=AssertionError("existing S3 session must be adopted"))
        monkeypatch.setattr(storage, "create_multipart", unexpected)
        resumed = client.post(
            "/api/v1/uploads/multipart", headers=authorization(owner), json=payload
        )
        assert resumed.status_code == 201, resumed.text
        assert resumed.json()["upload"]["id"] == str(upload_id)
        assert unexpected.await_count == 0
        async with database.sessions() as session:
            intent = await session.get(MultipartTransfer, upload_id)
            assert intent is not None and intent.storage_upload_id == created[0]
        put(client, owner, str(upload_id), 1, b"intent")
        assert (
            client.delete(
                f"/api/v1/uploads/{upload_id}/multipart", headers=authorization(owner)
            ).status_code
            == 204
        )
        worker = MultipartWorker(database, storage, settings)
        assert await worker.cleanup_once() == 1
        with pytest.raises(S3Error) as error:
            await storage.multipart_parts(key, created[0])
        assert error.value.code == "NoSuchUpload"
    await database.close()
