from __future__ import annotations

import asyncio
import base64
import hashlib
import io
import wave
from datetime import UTC, datetime, timedelta
from typing import Any
from uuid import UUID, uuid4

import httpx2
import pytest
from fastapi.testclient import TestClient
from minio.error import S3Error
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import Message, StorageObject, UploadState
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


@pytest.mark.parametrize("recipient_deletes", [False, True])
async def test_direct_conversation_attachment_is_target_bound_and_private(
    api_client: TestClient,
    integration_settings: Settings,
    recipient_deletes: bool,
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

    files = [
        ("private.txt", "text/plain", b"private attachment"),
        ("private.png", "image/png", PNG_1X1),
    ]
    upload_ids: list[str] = []
    for filename, content_type, data in files:
        prepared = _prepare(
            api_client,
            alice_token,
            None,
            data,
            filename=filename,
            content_type=content_type,
            conversation_id=conversation["id"],
        ).json()
        assert _upload(prepared, data, filename, content_type) in {200, 204}
        completed = api_client.post(
            f"/api/v1/uploads/{prepared['id']}/complete",
            headers=authorization(alice_token),
            json={},
        )
        assert completed.status_code == 200
        upload_ids.append(prepared["id"])
    message = api_client.post(
        f"/api/v1/direct-conversations/{conversation['id']}/messages",
        headers={**authorization(alice_token), "Idempotency-Key": "private-file"},
        json={"attachment_ids": upload_ids},
    )
    assert message.status_code == 201, message.text
    for upload_id, (_, _, expected) in zip(upload_ids, files, strict=True):
        url = f"/api/v1/uploads/{upload_id}/content"
        assert api_client.get(url, headers=authorization(bob_token)).content == expected
        assert api_client.get(url, headers=authorization(outsider_token)).status_code == 404
    path = f"/api/v1/messages/{message.json()['id']}"
    assert api_client.delete(path, headers=authorization(outsider_token)).status_code == 404
    deleting_token = bob_token if recipient_deletes else alice_token
    assert api_client.delete(path, headers=authorization(deleting_token)).status_code == 204
    for token in (alice_token, bob_token):
        headers = authorization(token)
        deleted = api_client.get(path, headers=headers).json()
        assert deleted["deleted_at"] is not None
        assert deleted["attachments"] == []
        for upload_id in upload_ids:
            content = api_client.get(f"/api/v1/uploads/{upload_id}/content", headers=headers)
            assert content.status_code == 404
    assert await run_upload_cleanup(100) == len(files)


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


class _ConcurrentTransitionScanner:
    def __init__(self, settings: Settings, final_state: UploadState) -> None:
        self.settings = settings
        self.final_state = final_state

    async def ping(self) -> None:
        return None

    async def scan(self, data: Any) -> ScanResult:
        digest = hashlib.sha256()
        if isinstance(data, bytes):
            digest.update(data)
        else:
            data.seek(0)
            while chunk := data.read(64 * 1024):
                digest.update(chunk)
        database = Database(self.settings)
        try:
            async with database.sessions() as session:
                upload = await session.scalar(
                    select(StorageObject).where(
                        StorageObject.expected_checksum_sha256 == digest.hexdigest(),
                        StorageObject.state == UploadState.QUARANTINED,
                    )
                )
                assert upload is not None
                upload.state = self.final_state
                upload.scan_result = f"concurrent_{self.final_state.value}"
                if self.final_state is UploadState.READY:
                    upload.completed_at = datetime.now(UTC)
                await session.commit()
        finally:
            await database.close()
        return ScanResult(ScanStatus.CLEAN, "scanner_result_must_not_overwrite_transition")


class _FailingDeleteStorage:
    def __init__(self, delegate: Any) -> None:
        self.delegate = delegate

    def __getattr__(self, name: str) -> Any:
        return getattr(self.delegate, name)

    async def delete(self, _object_key: str) -> None:
        raise OSError("deterministic object deletion failure")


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
        == 201
    )
    assert (
        _prepare(
            api_client,
            owner_token,
            channel_id,
            b"x",
            filename="large.txt",
            content_type="text/plain",
            size=101 * 1024 * 1024,
        ).status_code
        == 201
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
            upload.expires_at = datetime.now(UTC) - timedelta(
                seconds=integration_settings.upload_completion_grace_seconds + 1
            )
            upload.created_at = upload.expires_at - timedelta(seconds=1)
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
        assert quota.status_code == 201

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
            abandoned_row.expires_at = datetime.now(UTC) - timedelta(
                seconds=integration_settings.upload_completion_grace_seconds + 1
            )
            abandoned_row.created_at = abandoned_row.expires_at - timedelta(seconds=1)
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
    assert type_response.status_code == 200
    assert type_response.json()["detected_content_type"] == "application/octet-stream"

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
        assert second.status_code == 201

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


async def test_upload_state_idempotency_delete_and_attachment_consistency(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    _, channel_id = _community(api_client, owner_token, member_token)
    owner_headers = authorization(owner_token)
    member_headers = authorization(member_token)

    missing = api_client.get(f"/api/v1/uploads/{uuid4()}", headers=owner_headers)
    assert missing.status_code == 404
    assert missing.json()["error"]["code"] == "upload_not_found"

    ready_data = b"ready attachment"
    ready = _prepare(
        api_client,
        owner_token,
        channel_id,
        ready_data,
        filename="ready.txt",
        content_type="text/plain",
    ).json()
    private_pending = api_client.get(f"/api/v1/uploads/{ready['id']}", headers=member_headers)
    assert private_pending.status_code == 404
    assert private_pending.json()["error"]["code"] == "upload_not_found"
    assert _upload(ready, ready_data, "ready.txt", "text/plain") in {200, 204}
    completed = api_client.post(
        f"/api/v1/uploads/{ready['id']}/complete", headers=owner_headers, json={}
    )
    repeated = api_client.post(
        f"/api/v1/uploads/{ready['id']}/complete", headers=owner_headers, json={}
    )
    assert completed.status_code == repeated.status_code == 200
    assert repeated.json()["id"] == completed.json()["id"]
    assert repeated.json()["state"] == "ready"

    attached = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**owner_headers, "Idempotency-Key": "first-attachment"},
        json={"content": "Attached", "attachment_ids": [ready["id"]]},
    )
    assert attached.status_code == 201
    reused = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**owner_headers, "Idempotency-Key": "reused-attachment"},
        json={"content": "Reused", "attachment_ids": [ready["id"]]},
    )
    assert reused.status_code == 409
    assert reused.json()["error"]["code"] == "attachment_in_use"
    in_use_delete = api_client.delete(f"/api/v1/uploads/{ready['id']}", headers=owner_headers)
    assert in_use_delete.status_code == 409
    assert in_use_delete.json()["error"]["code"] == "upload_in_use"

    missing_attachment = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**owner_headers, "Idempotency-Key": "missing-attachment"},
        json={"content": "Missing", "attachment_ids": [str(uuid4())]},
    )
    assert missing_attachment.status_code == 422
    assert missing_attachment.json()["error"]["code"] == "attachment_unavailable"

    rejected_data = b"reject then conflict"
    rejected = _prepare(
        api_client,
        owner_token,
        channel_id,
        rejected_data,
        filename="rejected.txt",
        content_type="text/plain",
        checksum="0" * 64,
    ).json()
    assert _upload(rejected, rejected_data, "rejected.txt", "text/plain") in {200, 204}
    first_rejection = api_client.post(
        f"/api/v1/uploads/{rejected['id']}/complete", headers=owner_headers, json={}
    )
    repeated_rejection = api_client.post(
        f"/api/v1/uploads/{rejected['id']}/complete", headers=owner_headers, json={}
    )
    assert first_rejection.status_code == 422
    assert first_rejection.json()["error"]["code"] == "checksum_mismatch"
    assert repeated_rejection.status_code == 409
    assert repeated_rejection.json()["error"]["code"] == "upload_not_completable"

    deleted_data = b"delete me"
    deletable = _prepare(
        api_client,
        owner_token,
        channel_id,
        deleted_data,
        filename="delete.txt",
        content_type="text/plain",
    ).json()
    assert _upload(deletable, deleted_data, "delete.txt", "text/plain") in {200, 204}
    first_delete = api_client.delete(f"/api/v1/uploads/{deletable['id']}", headers=owner_headers)
    second_delete = api_client.delete(f"/api/v1/uploads/{deletable['id']}", headers=owner_headers)
    assert first_delete.status_code == second_delete.status_code == 204

    corrupt_data = b"missing verified metadata"
    corrupt = _prepare(
        api_client,
        owner_token,
        channel_id,
        corrupt_data,
        filename="corrupt.txt",
        content_type="text/plain",
    ).json()
    assert _upload(corrupt, corrupt_data, "corrupt.txt", "text/plain") in {200, 204}
    assert (
        api_client.post(
            f"/api/v1/uploads/{corrupt['id']}/complete", headers=owner_headers, json={}
        ).status_code
        == 200
    )

    voice_data = _wav(100)
    corrupt_voice = _prepare(
        api_client,
        owner_token,
        channel_id,
        voice_data,
        filename="corrupt.wav",
        content_type="audio/wav",
        purpose="voice_message",
    ).json()
    assert _upload(corrupt_voice, voice_data, "corrupt.wav", "audio/wav") in {200, 204}
    assert (
        api_client.post(
            f"/api/v1/uploads/{corrupt_voice['id']}/complete",
            headers=owner_headers,
            json={},
        ).status_code
        == 200
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            deleted_row = await session.get(StorageObject, UUID(deletable["id"]))
            corrupt_row = await session.get(StorageObject, UUID(corrupt["id"]))
            corrupt_voice_row = await session.get(StorageObject, UUID(corrupt_voice["id"]))
            assert deleted_row is not None
            assert deleted_row.state is UploadState.DELETED
            assert deleted_row.deleted_at is not None
            assert corrupt_row is not None and corrupt_voice_row is not None
            corrupt_row.detected_content_type = None
            corrupt_voice_row.audio_codec = None
            await session.commit()

        corrupt_message = api_client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={**owner_headers, "Idempotency-Key": "corrupt-metadata"},
            json={"content": "Corrupt", "attachment_ids": [corrupt["id"]]},
        )
        assert corrupt_message.status_code == 422
        assert corrupt_message.json()["error"]["code"] == "attachment_unavailable"
        corrupt_voice_message = api_client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={**owner_headers, "Idempotency-Key": "corrupt-voice"},
            json={"attachment_ids": [corrupt_voice["id"]]},
        )
        assert corrupt_voice_message.status_code == 422
        assert corrupt_voice_message.json()["error"]["code"] == "attachment_unavailable"

        async with database.sessions() as session:
            rolled_back = list(
                (
                    await session.scalars(
                        select(Message).where(
                            Message.idempotency_key.in_(["corrupt-metadata", "corrupt-voice"])
                        )
                    )
                ).all()
            )
            assert rolled_back == []
    finally:
        await database.close()


async def test_concurrent_completion_state_is_refreshed_after_scanner(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    _, channel_id = _community(api_client, owner_token, member_token)
    owner_headers = authorization(owner_token)
    resources = api_client.app.state.resources
    original_scanner = resources.scanner

    try:
        for final_state, expected_status in (
            (UploadState.READY, 200),
            (UploadState.REJECTED, 409),
        ):
            data = f"concurrent {final_state.value}".encode()
            prepared = _prepare(
                api_client,
                owner_token,
                channel_id,
                data,
                filename=f"{final_state.value}.txt",
                content_type="text/plain",
            ).json()
            assert _upload(prepared, data, prepared["filename"], "text/plain") in {200, 204}
            resources.scanner = _ConcurrentTransitionScanner(integration_settings, final_state)

            response = api_client.post(
                f"/api/v1/uploads/{prepared['id']}/complete", headers=owner_headers, json={}
            )
            assert response.status_code == expected_status, response.text
            if final_state is UploadState.READY:
                assert response.json()["state"] == "ready"
            else:
                assert response.json()["error"]["code"] == "upload_not_completable"

            database = Database(integration_settings)
            try:
                async with database.sessions() as session:
                    stored = await session.get(StorageObject, UUID(prepared["id"]))
                    assert stored is not None
                    assert stored.state is final_state
                    assert stored.scan_result == f"concurrent_{final_state.value}"
            finally:
                await database.close()
    finally:
        resources.scanner = original_scanner


async def test_cleanup_records_expiry_but_retries_failed_physical_delete(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    member_token, _ = _account(api_client, "member")
    _, channel_id = _community(api_client, owner_token, member_token)
    prepared = _prepare(
        api_client,
        owner_token,
        channel_id,
        b"cleanup retry",
        filename="cleanup.txt",
        content_type="text/plain",
    ).json()
    resources = api_client.app.state.resources
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            upload = await session.get(StorageObject, UUID(prepared["id"]))
            assert upload is not None
            upload.expires_at = datetime.now(UTC) - timedelta(
                seconds=integration_settings.upload_completion_grace_seconds + 1
            )
            upload.created_at = upload.expires_at - timedelta(seconds=1)
            await session.commit()

        async with database.sessions() as session:
            failing = UploadService(
                session,
                _FailingDeleteStorage(resources.storage),
                resources.scanner,
                integration_settings,
            )
            assert await failing.cleanup_abandoned(limit=10) == 0
        async with database.sessions() as session:
            retained = await session.get(StorageObject, UUID(prepared["id"]))
            assert retained is not None
            assert retained.state is UploadState.EXPIRED
            assert retained.deleted_at is None

        async with database.sessions() as session:
            retrying = UploadService(
                session, resources.storage, resources.scanner, integration_settings
            )
            assert await retrying.cleanup_abandoned(limit=10) == 1
        async with database.sessions() as session:
            removed = await session.get(StorageObject, UUID(prepared["id"]))
            assert removed is not None
            assert removed.deleted_at is not None
    finally:
        await database.close()


async def test_avatar_assignment_access_replacement_and_profile_events(
    api_client: TestClient, integration_settings: Settings
) -> None:
    alice, alice_id = _account(api_client, "avatar.alice")
    bob, bob_id = _account(api_client, "avatar.bob")
    _community(api_client, alice, bob)
    alice_headers, bob_headers = authorization(alice), authorization(bob)
    prepared = _prepare(
        api_client,
        alice,
        None,
        PNG_1X1,
        filename="avatar.png",
        content_type="image/png",
        purpose="avatar",
    )
    assert prepared.status_code == 201, prepared.text
    upload = prepared.json()
    assert (
        api_client.patch(
            "/api/v1/users/me", headers=alice_headers, json={"avatar_upload_id": upload["id"]}
        ).status_code
        == 422
    )
    _upload(upload, PNG_1X1, "avatar.png", "image/png")
    assert (
        api_client.post(
            f"/api/v1/uploads/{upload['id']}/complete", headers=alice_headers, json={}
        ).status_code
        == 200
    )
    assert (
        api_client.patch(
            "/api/v1/users/me", headers=bob_headers, json={"avatar_upload_id": upload["id"]}
        ).status_code
        == 422
    )
    updated = api_client.patch(
        "/api/v1/users/me", headers=alice_headers, json={"avatar_upload_id": upload["id"]}
    )
    assert updated.status_code == 200, updated.text
    assert updated.json()["avatar_storage_id"] == upload["id"]
    content = f"/api/v1/uploads/{upload['id']}/content"
    assert api_client.get(content, headers=bob_headers).content == PNG_1X1
    assert api_client.get(content).status_code == 401
    assert (
        api_client.delete(f"/api/v1/uploads/{upload['id']}", headers=alice_headers).status_code
        == 409
    )
    from orbitchat.db.models import OutboxEvent

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            events = list(
                await session.scalars(
                    select(OutboxEvent).where(OutboxEvent.event_type == "user.profile_updated")
                )
            )
            assert {str(event.recipient_user_id) for event in events} == {alice_id, bob_id}
            assert all(event.data["user"]["avatar_storage_id"] == upload["id"] for event in events)
    finally:
        await database.close()
    cleared = api_client.patch(
        "/api/v1/users/me", headers=alice_headers, json={"avatar_upload_id": None}
    )
    assert cleared.status_code == 200
    assert cleared.json()["avatar_storage_id"] is None
    assert api_client.get(content, headers=bob_headers).status_code == 404


def test_avatar_upload_policy(api_client: TestClient) -> None:
    token, _ = _account(api_client, "avatar.policy")
    for mime, name in [
        ("text/plain", "file.txt"),
        ("image/gif", "file.gif"),
        ("image/webp", "file.webp"),
    ]:
        response = _prepare(
            api_client, token, None, b"invalid", filename=name, content_type=mime, purpose="avatar"
        )
        assert response.status_code == 422
    oversized = _prepare(
        api_client,
        token,
        None,
        PNG_1X1,
        filename="avatar.png",
        content_type="image/png",
        purpose="avatar",
        size=5 * 1024 * 1024 + 1,
    )
    assert oversized.status_code == 201
    malformed = PNG_1X1[:-12]
    response = _prepare(
        api_client,
        token,
        None,
        malformed,
        filename="avatar.png",
        content_type="image/png",
        purpose="avatar",
    )
    assert response.status_code == 201
    _upload(response.json(), malformed, "avatar.png", "image/png")
    completed = api_client.post(
        f"/api/v1/uploads/{response.json()['id']}/complete", headers=authorization(token), json={}
    )
    assert completed.status_code == 422
