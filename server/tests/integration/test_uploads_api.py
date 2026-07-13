from __future__ import annotations

import asyncio
import base64
import hashlib
import io
import wave
from datetime import UTC, datetime, timedelta
from typing import Any
from uuid import UUID

import httpx2
import pytest
from fastapi.testclient import TestClient
from minio.error import S3Error
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import StorageObject, UploadState
from orbitchat.db.session import Database
from orbitchat.resources import ApplicationResources
from orbitchat.uploads.cleanup import _run as run_upload_cleanup
from orbitchat.uploads.scanner import ScanResult, ScanStatus
from orbitchat.uploads.service import UploadService
from tests.helpers import authorization, register

PNG_1X1 = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
)

pytestmark = pytest.mark.integration


def _account(client: TestClient, username: str) -> tuple[str, str]:
    token, _, _ = register(client, username)
    user_id = client.get("/api/v1/users/me", headers=authorization(token)).json()["id"]
    return token, str(user_id)


def _community(client: TestClient, owner_token: str, member_token: str) -> tuple[str, str]:
    owner_headers = authorization(owner_token)
    server = client.post("/api/v1/servers", headers=owner_headers, json={"name": "Uploads"}).json()
    channel = client.post(
        f"/api/v1/servers/{server['id']}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "files"},
    ).json()
    invite = client.post(
        f"/api/v1/servers/{server['id']}/invites", headers=owner_headers, json={}
    ).json()
    assert (
        client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=authorization(member_token)
        ).status_code
        == 200
    )
    return str(server["id"]), str(channel["id"])


def _prepare(
    client: TestClient,
    token: str,
    channel_id: str | None,
    data: bytes,
    *,
    filename: str,
    content_type: str,
    purpose: str = "attachment",
    checksum: str | None = None,
    size: int | None = None,
    conversation_id: str | None = None,
) -> Any:
    return client.post(
        "/api/v1/uploads/prepare",
        headers=authorization(token),
        json={
            "filename": filename,
            "content_type": content_type,
            "size": len(data) if size is None else size,
            "checksum_sha256": checksum or hashlib.sha256(data).hexdigest(),
            "purpose": purpose,
            "channel_id": channel_id,
            "conversation_id": conversation_id,
        },
    )


def _upload_response(
    prepared: dict[str, Any], data: bytes, filename: str, content_type: str
) -> httpx2.Response:
    with httpx2.Client(trust_env=False) as client:
        return client.post(
            str(prepared["upload_url"]),
            data=prepared["upload_fields"],
            files={"file": (filename, data, content_type)},
        )


def _upload(prepared: dict[str, Any], data: bytes, filename: str, content_type: str) -> int:
    response = _upload_response(prepared, data, filename, content_type)
    if response.status_code >= 400:
        raise AssertionError(f"MinIO POST failed: {response.status_code} {response.text}")
    return response.status_code


def _wav(duration_ms: int = 100) -> bytes:
    output = io.BytesIO()
    with wave.open(output, "wb") as audio:
        audio.setnchannels(1)
        audio.setsampwidth(2)
        audio.setframerate(8_000)
        audio.writeframes(b"\x00\x00" * (8_000 * duration_ms // 1000))
    return output.getvalue()


async def test_attachment_upload_message_authorization_download_and_cleanup(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    outsider_token, _ = _account(api_client, "outsider")
    _, channel_id = _community(api_client, owner_token, member_token)

    prepared_response = _prepare(
        api_client,
        owner_token,
        channel_id,
        PNG_1X1,
        filename="orbit.png",
        content_type="image/png",
    )
    assert prepared_response.status_code == 201, prepared_response.text
    prepared = prepared_response.json()
    assert prepared["state"] == "pending"
    assert prepared["upload_method"] == "POST"
    assert "development-only-minio-secret" not in str(prepared)
    assert _upload(prepared, PNG_1X1, "orbit.png", "image/png") in {200, 204}

    completed = api_client.post(
        f"/api/v1/uploads/{prepared['id']}/complete",
        headers=authorization(owner_token),
        json={},
    )
    assert completed.status_code == 200, completed.text
    assert completed.json()["state"] == "ready"
    assert (completed.json()["image_width"], completed.json()["image_height"]) == (1, 1)
    owner_download = api_client.get(
        completed.json()["download_path"], headers=authorization(owner_token)
    )
    assert owner_download.content == PNG_1X1
    assert owner_download.headers["x-content-type-options"] == "nosniff"
    assert owner_download.headers["content-disposition"].startswith("attachment;")

    created = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**authorization(owner_token), "Idempotency-Key": "attachment-message"},
        json={"content": "Image from orbit", "attachment_ids": [prepared["id"]]},
    )
    assert created.status_code == 201, created.text
    assert created.json()["attachments"][0]["upload_id"] == prepared["id"]
    replay = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**authorization(owner_token), "Idempotency-Key": "attachment-message"},
        json={"content": "Image from orbit", "attachment_ids": [prepared["id"]]},
    )
    assert replay.status_code == 200
    assert replay.json()["id"] == created.json()["id"]

    assert (
        api_client.get(
            f"/api/v1/uploads/{prepared['id']}", headers=authorization(member_token)
        ).status_code
        == 200
    )
    assert (
        api_client.get(
            f"/api/v1/uploads/{prepared['id']}/content", headers=authorization(member_token)
        ).content
        == PNG_1X1
    )
    for suffix in ("", "/content"):
        assert (
            api_client.get(
                f"/api/v1/uploads/{prepared['id']}{suffix}",
                headers=authorization(outsider_token),
            ).status_code
            == 404
        )
    assert (
        api_client.delete(
            f"/api/v1/uploads/{prepared['id']}", headers=authorization(owner_token)
        ).status_code
        == 409
    )

    assert (
        api_client.delete(
            f"/api/v1/messages/{created.json()['id']}", headers=authorization(owner_token)
        ).status_code
        == 204
    )
    deleted = api_client.get(
        f"/api/v1/uploads/{prepared['id']}", headers=authorization(owner_token)
    )
    assert deleted.json()["state"] == "deleted"
    assert (
        api_client.get(
            f"/api/v1/uploads/{prepared['id']}/content", headers=authorization(owner_token)
        ).status_code
        == 404
    )

    resources = ApplicationResources.create(integration_settings)
    try:
        async with resources.database.sessions() as session:
            cleaned = await UploadService(
                session, resources.storage, resources.scanner, integration_settings
            ).cleanup_abandoned()
            assert cleaned == 1
            upload = await session.get(StorageObject, UUID(prepared["id"]))
            assert upload is not None and upload.deleted_at is not None
        with pytest.raises(S3Error):
            await resources.storage.stat(await _storage_key(integration_settings, prepared["id"]))
    finally:
        await resources.close()


async def test_direct_conversation_attachment_is_target_bound_and_private(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    alice_token, _ = _account(api_client, "alice")
    bob_token, bob_id = _account(api_client, "bob")
    outsider_token, _ = _account(api_client, "outsider")
    friend_request = api_client.post(
        "/api/v1/friends/requests",
        headers=authorization(alice_token),
        json={"recipient_id": bob_id},
    ).json()
    assert (
        api_client.post(
            f"/api/v1/friends/requests/{friend_request['id']}/accept",
            headers=authorization(bob_token),
        ).status_code
        == 200
    )
    conversation = api_client.post(
        "/api/v1/direct-conversations",
        headers=authorization(alice_token),
        json={"participant_id": bob_id},
    ).json()

    data = b"private attachment"
    prepared = _prepare(
        api_client,
        alice_token,
        None,
        data,
        filename="private.txt",
        content_type="text/plain",
        conversation_id=conversation["id"],
    ).json()
    assert _upload(prepared, data, "private.txt", "text/plain") in {200, 204}
    assert (
        api_client.post(
            f"/api/v1/uploads/{prepared['id']}/complete",
            headers=authorization(alice_token),
            json={},
        ).status_code
        == 200
    )
    message = api_client.post(
        f"/api/v1/direct-conversations/{conversation['id']}/messages",
        headers={**authorization(alice_token), "Idempotency-Key": "private-file"},
        json={"attachment_ids": [prepared["id"]]},
    )
    assert message.status_code == 201, message.text
    assert (
        api_client.get(
            f"/api/v1/uploads/{prepared['id']}/content", headers=authorization(bob_token)
        ).content
        == data
    )
    assert (
        api_client.get(
            f"/api/v1/uploads/{prepared['id']}/content",
            headers=authorization(outsider_token),
        ).status_code
        == 404
    )
    assert (
        api_client.delete(
            f"/api/v1/messages/{message.json()['id']}", headers=authorization(alice_token)
        ).status_code
        == 204
    )
    assert await run_upload_cleanup(100) == 1


async def _storage_key(settings: Settings, upload_id: str) -> str:
    database = Database(settings)
    try:
        async with database.sessions() as session:
            upload = await session.get(StorageObject, UUID(upload_id))
            assert upload is not None
            return upload.object_key
    finally:
        await database.close()


async def _put_direct(settings: Settings, upload_id: str, data: bytes, content_type: str) -> str:
    resources = ApplicationResources.create(settings)
    try:
        object_key = await _storage_key(settings, upload_id)
        await asyncio.to_thread(
            resources.storage.client.put_object,
            resources.storage.bucket,
            object_key,
            io.BytesIO(data),
            len(data),
            content_type,
        )
        return object_key
    finally:
        await resources.close()


class _InfectedScanner:
    async def ping(self) -> None:
        return None

    async def scan(self, data: bytes) -> ScanResult:
        del data
        return ScanResult(ScanStatus.INFECTED, "infected:test-signature")


class _UnavailableScanner:
    async def ping(self) -> None:
        raise ConnectionError("scanner unavailable")

    async def scan(self, data: bytes) -> ScanResult:
        del data
        raise ConnectionError("scanner unavailable")


class _UnavailablePrepareStorage:
    async def presigned_post(self, *args: Any, **kwargs: Any) -> tuple[str, dict[str, str]]:
        del args, kwargs
        raise OSError("storage unavailable")


class _UnavailableDownloadStorage:
    def __init__(self, delegate: Any) -> None:
        self.delegate = delegate

    def __getattr__(self, name: str) -> Any:
        return getattr(self.delegate, name)

    async def get(self, object_key: str) -> Any:
        del object_key
        raise OSError("storage unavailable")


def test_verified_voice_message_and_attachment_scope_rules(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    server_id, channel_id = _community(api_client, owner_token, member_token)
    other_channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=authorization(owner_token),
        json={"type": "text", "name": "other"},
    ).json()
    voice_data = _wav(100)
    voice = _prepare(
        api_client,
        owner_token,
        channel_id,
        voice_data,
        filename="voice.wav",
        content_type="audio/wav",
        purpose="voice_message",
    ).json()
    assert _upload(voice, voice_data, "voice.wav", "audio/wav") in {200, 204}
    completed = api_client.post(
        f"/api/v1/uploads/{voice['id']}/complete",
        headers=authorization(owner_token),
        json={"waveform": [0, 64, 128, 255]},
    )
    assert completed.status_code == 200, completed.text
    assert completed.json()["voice"] == {
        "duration_ms": 100,
        "codec": "pcm_s16le",
        "mime_type": "audio/wav",
        "waveform": [0, 64, 128, 255],
    }
    message = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**authorization(owner_token), "Idempotency-Key": "voice-only"},
        json={"attachment_ids": [voice["id"]]},
    )
    assert message.status_code == 201, message.text
    assert message.json()["content"] is None
    assert message.json()["attachments"][0]["voice"]["duration_ms"] == 100

    wrong_scope_data = b"scope bound"
    wrong_scope = _prepare(
        api_client,
        owner_token,
        other_channel["id"],
        wrong_scope_data,
        filename="scope.txt",
        content_type="text/plain",
    ).json()
    assert _upload(wrong_scope, wrong_scope_data, "scope.txt", "text/plain") in {200, 204}
    assert (
        api_client.post(
            f"/api/v1/uploads/{wrong_scope['id']}/complete",
            headers=authorization(owner_token),
            json={},
        ).status_code
        == 200
    )
    denied = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**authorization(owner_token), "Idempotency-Key": "wrong-scope"},
        json={"content": "No", "attachment_ids": [wrong_scope["id"]]},
    )
    assert denied.status_code == 422
    assert denied.json()["error"]["code"] == "attachment_unavailable"


async def test_upload_validation_expiry_quota_and_physical_cleanup(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    outsider_token, _ = _account(api_client, "outsider")
    _, channel_id = _community(api_client, owner_token, member_token)

    assert (
        _prepare(
            api_client,
            owner_token,
            channel_id,
            b"bad",
            filename="payload.exe",
            content_type="application/x-msdownload",
        ).status_code
        == 422
    )
    assert (
        _prepare(
            api_client,
            owner_token,
            channel_id,
            b"x",
            filename="large.txt",
            content_type="text/plain",
            size=integration_settings.upload_max_bytes + 1,
        ).status_code
        == 413
    )

    mismatch_data = b"claimed checksum differs"
    mismatch = _prepare(
        api_client,
        owner_token,
        channel_id,
        mismatch_data,
        filename="mismatch.txt",
        content_type="text/plain",
        checksum="0" * 64,
    ).json()
    assert _upload(mismatch, mismatch_data, "mismatch.txt", "text/plain") in {200, 204}
    rejected = api_client.post(
        f"/api/v1/uploads/{mismatch['id']}/complete",
        headers=authorization(owner_token),
        json={},
    )
    assert rejected.status_code == 422
    assert rejected.json()["error"]["code"] == "checksum_mismatch"
    assert (
        api_client.get(
            f"/api/v1/uploads/{mismatch['id']}", headers=authorization(owner_token)
        ).json()["state"]
        == "rejected"
    )
    assert (
        api_client.post(
            f"/api/v1/uploads/{mismatch['id']}/complete",
            headers=authorization(outsider_token),
            json={},
        ).status_code
        == 404
    )

    missing_data = b"not uploaded"
    missing = _prepare(
        api_client,
        owner_token,
        channel_id,
        missing_data,
        filename="missing.txt",
        content_type="text/plain",
    ).json()
    assert (
        api_client.post(
            f"/api/v1/uploads/{missing['id']}/complete",
            headers=authorization(owner_token),
            json={},
        ).status_code
        == 409
    )
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            upload = await session.get(StorageObject, UUID(missing["id"]))
            assert upload is not None
            upload.created_at = datetime.now(UTC) - timedelta(seconds=2)
            upload.expires_at = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
    finally:
        await database.close()
    expired = api_client.post(
        f"/api/v1/uploads/{missing['id']}/complete",
        headers=authorization(owner_token),
        json={},
    )
    assert expired.status_code == 410
    assert expired.json()["error"]["code"] == "upload_expired"

    quota_settings = integration_settings.model_copy(update={"user_storage_quota_bytes": 4})
    with TestClient(create_app(quota_settings)) as quota_client:
        quota_token, _ = _account(quota_client, "quotauser")
        quota_member, _ = _account(quota_client, "quotamember")
        _, quota_channel = _community(quota_client, quota_token, quota_member)
        quota = _prepare(
            quota_client,
            quota_token,
            quota_channel,
            b"12345",
            filename="quota.txt",
            content_type="text/plain",
        )
        assert quota.status_code == 413
        assert quota.json()["error"]["code"] == "user_storage_quota_exceeded"

    abandoned_data = b"abandoned"
    abandoned = _prepare(
        api_client,
        owner_token,
        channel_id,
        abandoned_data,
        filename="abandoned.txt",
        content_type="text/plain",
    ).json()
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            abandoned_row = await session.get(StorageObject, UUID(abandoned["id"]))
            assert abandoned_row is not None
            abandoned_row.created_at = datetime.now(UTC) - timedelta(seconds=2)
            abandoned_row.expires_at = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
    finally:
        await database.close()

    assert await run_upload_cleanup(100) == 1
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            expired_row = await session.get(StorageObject, UUID(abandoned["id"]))
            assert expired_row is not None
            assert expired_row.state is UploadState.EXPIRED
            assert expired_row.deleted_at is not None
    finally:
        await database.close()


async def test_upload_policy_server_verification_and_server_quota(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    _, channel_id = _community(api_client, owner_token, member_token)

    policy_data = b"four"
    policy = _prepare(
        api_client,
        owner_token,
        channel_id,
        policy_data,
        filename="policy.txt",
        content_type="text/plain",
    ).json()
    rejected_post = _upload_response(policy, b"five!", "policy.txt", "text/plain")
    assert rejected_post.status_code == 400

    wrong_size = _prepare(
        api_client,
        owner_token,
        channel_id,
        policy_data,
        filename="size.txt",
        content_type="text/plain",
    ).json()
    await _put_direct(integration_settings, wrong_size["id"], b"five!", "text/plain")
    size_response = api_client.post(
        f"/api/v1/uploads/{wrong_size['id']}/complete",
        headers=authorization(owner_token),
        json={},
    )
    assert size_response.status_code == 422
    assert size_response.json()["error"]["code"] == "size_mismatch"

    wrong_type = _prepare(
        api_client,
        owner_token,
        channel_id,
        PNG_1X1,
        filename="pretend.txt",
        content_type="text/plain",
    ).json()
    await _put_direct(integration_settings, wrong_type["id"], PNG_1X1, "text/plain")
    type_response = api_client.post(
        f"/api/v1/uploads/{wrong_type['id']}/complete",
        headers=authorization(owner_token),
        json={},
    )
    assert type_response.status_code == 422
    assert type_response.json()["error"]["code"] == "content_type_mismatch"

    no_waveform = _prepare(
        api_client,
        owner_token,
        channel_id,
        b"waveform is not audio",
        filename="waveform.txt",
        content_type="text/plain",
    ).json()
    assert _upload(no_waveform, b"waveform is not audio", "waveform.txt", "text/plain") in {
        200,
        204,
    }
    waveform_response = api_client.post(
        f"/api/v1/uploads/{no_waveform['id']}/complete",
        headers=authorization(owner_token),
        json={"waveform": [1, 2, 3]},
    )
    assert waveform_response.status_code == 422
    assert waveform_response.json()["error"]["code"] == "waveform_not_allowed"

    quota_settings = integration_settings.model_copy(
        update={"server_storage_quota_bytes": 4, "user_storage_quota_bytes": 100}
    )
    with TestClient(create_app(quota_settings)) as quota_client:
        quota_owner, _ = _account(quota_client, "quotaowner")
        quota_member, _ = _account(quota_client, "quotamember")
        _, quota_channel = _community(quota_client, quota_owner, quota_member)
        first = _prepare(
            quota_client,
            quota_owner,
            quota_channel,
            b"123",
            filename="first.txt",
            content_type="text/plain",
        )
        assert first.status_code == 201
        second = _prepare(
            quota_client,
            quota_member,
            quota_channel,
            b"45",
            filename="second.txt",
            content_type="text/plain",
        )
        assert second.status_code == 413
        assert second.json()["error"]["code"] == "server_storage_quota_exceeded"

    duration_settings = integration_settings.model_copy(update={"voice_max_duration_ms": 1_000})
    with TestClient(create_app(duration_settings)) as duration_client:
        duration_owner, _ = _account(duration_client, "durationowner")
        duration_member, _ = _account(duration_client, "durationmember")
        _, duration_channel = _community(duration_client, duration_owner, duration_member)
        long_voice_data = _wav(1_100)
        long_voice = _prepare(
            duration_client,
            duration_owner,
            duration_channel,
            long_voice_data,
            filename="too-long.wav",
            content_type="audio/wav",
            purpose="voice_message",
        ).json()
        assert _upload(long_voice, long_voice_data, "too-long.wav", "audio/wav") in {200, 204}
        too_long = duration_client.post(
            f"/api/v1/uploads/{long_voice['id']}/complete",
            headers=authorization(duration_owner),
            json={},
        )
        assert too_long.status_code == 422
        assert too_long.json()["error"]["code"] == "voice_duration_exceeded"


async def test_scanner_failure_retry_malware_rejection_and_attachment_ownership(
    integration_settings: Settings,
) -> None:
    with TestClient(create_app(integration_settings)) as client:
        owner_token, _ = _account(client, "owner")
        member_token, _ = _account(client, "member")
        _, channel_id = _community(client, owner_token, member_token)
        resources = client.app.state.resources
        real_storage = resources.storage

        resources.storage = _UnavailablePrepareStorage()
        storage_failure = _prepare(
            client,
            owner_token,
            channel_id,
            b"prepare failure",
            filename="prepare.txt",
            content_type="text/plain",
        )
        assert storage_failure.status_code == 503
        assert storage_failure.json()["error"]["code"] == "storage_unavailable"
        database = Database(integration_settings)
        try:
            async with database.sessions() as session:
                failed_upload = await session.scalar(
                    select(StorageObject).where(StorageObject.scan_result == "prepare_failed")
                )
                assert failed_upload is not None
                assert failed_upload.state is UploadState.REJECTED
        finally:
            await database.close()
        resources.storage = real_storage

        retry_data = b"retry after scanner outage"
        retry = _prepare(
            client,
            owner_token,
            channel_id,
            retry_data,
            filename="retry.txt",
            content_type="text/plain",
        ).json()
        assert _upload(retry, retry_data, "retry.txt", "text/plain") in {200, 204}
        clean_scanner = resources.scanner
        resources.scanner = _UnavailableScanner()
        unavailable = client.post(
            f"/api/v1/uploads/{retry['id']}/complete",
            headers=authorization(owner_token),
            json={},
        )
        assert unavailable.status_code == 503
        assert unavailable.json()["error"]["code"] == "scanner_unavailable"
        quarantined = client.get(
            f"/api/v1/uploads/{retry['id']}", headers=authorization(owner_token)
        )
        assert quarantined.json()["state"] == "quarantined"
        resources.scanner = clean_scanner
        assert (
            client.post(
                f"/api/v1/uploads/{retry['id']}/complete",
                headers=authorization(owner_token),
                json={},
            ).json()["state"]
            == "ready"
        )
        resources.storage = _UnavailableDownloadStorage(real_storage)
        unavailable_download = client.get(
            f"/api/v1/uploads/{retry['id']}/content", headers=authorization(owner_token)
        )
        assert unavailable_download.status_code == 503
        assert unavailable_download.json()["error"]["code"] == "storage_unavailable"
        resources.storage = real_storage

        malware_data = b"scanner test payload"
        malware = _prepare(
            client,
            owner_token,
            channel_id,
            malware_data,
            filename="malware.txt",
            content_type="text/plain",
        ).json()
        assert _upload(malware, malware_data, "malware.txt", "text/plain") in {200, 204}
        resources.scanner = _InfectedScanner()
        infected = client.post(
            f"/api/v1/uploads/{malware['id']}/complete",
            headers=authorization(owner_token),
            json={},
        )
        assert infected.status_code == 422
        assert infected.json()["error"]["code"] == "malware_detected"
        rejected = client.get(
            f"/api/v1/uploads/{malware['id']}", headers=authorization(owner_token)
        )
        assert rejected.json()["state"] == "rejected"
        with pytest.raises(S3Error):
            await resources.storage.stat(await _storage_key(integration_settings, malware["id"]))

        resources.scanner = clean_scanner
        member_data = b"member owned"
        member_upload = _prepare(
            client,
            member_token,
            channel_id,
            member_data,
            filename="member.txt",
            content_type="text/plain",
        ).json()
        assert _upload(member_upload, member_data, "member.txt", "text/plain") in {200, 204}
        assert (
            client.post(
                f"/api/v1/uploads/{member_upload['id']}/complete",
                headers=authorization(member_token),
                json={},
            ).status_code
            == 200
        )
        denied = client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={**authorization(owner_token), "Idempotency-Key": "other-owner"},
            json={"content": "No", "attachment_ids": [member_upload["id"]]},
        )
        assert denied.status_code == 422
        assert denied.json()["error"]["code"] == "attachment_unavailable"

        voice_data = _wav(100)
        voice = _prepare(
            client,
            owner_token,
            channel_id,
            voice_data,
            filename="exclusive.wav",
            content_type="audio/wav",
            purpose="voice_message",
        ).json()
        text_data = b"second attachment"
        text_upload = _prepare(
            client,
            owner_token,
            channel_id,
            text_data,
            filename="second.txt",
            content_type="text/plain",
        ).json()
        for prepared, data, filename, content_type in (
            (voice, voice_data, "exclusive.wav", "audio/wav"),
            (text_upload, text_data, "second.txt", "text/plain"),
        ):
            assert _upload(prepared, data, filename, content_type) in {200, 204}
            assert (
                client.post(
                    f"/api/v1/uploads/{prepared['id']}/complete",
                    headers=authorization(owner_token),
                    json={},
                ).status_code
                == 200
            )
        exclusive = client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={**authorization(owner_token), "Idempotency-Key": "voice-exclusive"},
            json={"attachment_ids": [voice["id"], text_upload["id"]]},
        )
        assert exclusive.status_code == 422
        assert exclusive.json()["error"]["code"] == "voice_attachment_exclusive"
