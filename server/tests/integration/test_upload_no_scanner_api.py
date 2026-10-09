from __future__ import annotations

import hashlib
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import OutboxEvent
from orbitchat.db.session import Database
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community, _prepare, _upload
from tests.unit.test_upload_no_scanner import UnavailableScanner

pytestmark = pytest.mark.integration


@pytest.mark.parametrize(
    ("filename", "mime", "data"),
    [
        ("archive.zip", "application/zip", b"PK\x03\x04\x00\xffopaque archive"),
        ("script.html", "text/html", b"<script>never inline</script>"),
        ("custom.blob", "application/x-custom", b"\xff\x00arbitrary bytes"),
        ("broken.png", "image/png", b"MZ\x00\xffnot an image"),
        ("empty", "application/octet-stream", b""),
    ],
)
async def test_no_scanner_http_roundtrip_preserves_opaque_bytes_and_permissions(
    integration_settings: Settings, filename: str, mime: str, data: bytes
) -> None:
    settings = integration_settings.model_copy(
        update={
            "malware_scanner_mode": "disabled",
            "clamav_host": "unreachable.invalid",
            "upload_max_bytes": 1,
            "user_storage_quota_bytes": 1,
            "server_storage_quota_bytes": 1,
        }
    )
    with TestClient(create_app(settings)) as client:
        client.app.state.resources.scanner = UnavailableScanner()
        health = client.get("/api/v1/health/ready")
        assert health.status_code == 200
        assert "scanner" not in health.json()["components"]
        owner, _ = _account(client, "noscan.owner")
        member, member_id = _account(client, "noscan.member")
        outsider, _ = _account(client, "noscan.outsider")
        _, channel = _community(client, owner, member)
        denied = _prepare(client, outsider, channel, data, filename=filename, content_type=mime)
        assert denied.status_code == 404
        prepared = _prepare(client, owner, channel, data, filename=filename, content_type=mime)
        assert prepared.status_code == 201, prepared.text
        metadata = prepared.json()
        assert _upload(metadata, data, filename, metadata["claimed_content_type"]) in {200, 204}
        complete_path = f"/api/v1/uploads/{metadata['id']}/complete"
        assert client.post(complete_path, headers=authorization(member), json={}).status_code == 404
        completed = client.post(complete_path, headers=authorization(owner), json={})
        assert completed.status_code == 200, completed.text
        result = completed.json()
        assert result["state"] == "ready" and result["scan_status"] == "not_scanned"
        assert result["actual_size"] == len(data)
        assert result["checksum_sha256"] == hashlib.sha256(data).hexdigest()
        assert result["detected_content_type"] == "application/octet-stream"
        # Replaying the original POST cannot replace the immutable promoted file.
        assert _upload(metadata, b"x" * len(data), filename, metadata["claimed_content_type"]) in {
            200,
            204,
        }
        assert client.post(complete_path, headers=authorization(owner), json={}).json() == result
        message = client.post(
            f"/api/v1/channels/{channel}/messages",
            headers={**authorization(owner), "Idempotency-Key": "unscanned-roundtrip"},
            json={"attachment_ids": [metadata["id"]]},
        )
        assert message.status_code == 201, message.text
        attachment = message.json()["attachments"][0]
        assert attachment["scan_status"] == "not_scanned" and attachment["size"] == len(data)
        download = client.get(result["download_path"], headers=authorization(member))
        assert download.status_code == 200 and download.content == data
        assert download.headers["content-type"] == "application/octet-stream"
        assert download.headers["content-disposition"].startswith("attachment;")
        assert download.headers["x-content-type-options"] == "nosniff"
        assert download.headers["content-length"] == str(len(data))
        assert (
            client.get(result["download_path"], headers=authorization(outsider)).status_code == 404
        )
        assert client.get(result["download_path"]).status_code == 401
        database = Database(settings)
        try:
            async with database.sessions() as session:
                event = await session.scalar(
                    select(OutboxEvent).where(
                        OutboxEvent.recipient_user_id == UUID(member_id),
                        OutboxEvent.event_type == "message.created",
                    )
                )
                assert event is not None
                assert event.data["message"]["attachments"][0]["scan_status"] == "not_scanned"
        finally:
            await database.close()


def test_disabled_scanner_policy_keeps_checksum_mismatch_rejected(
    integration_settings: Settings,
) -> None:
    with TestClient(
        create_app(integration_settings.model_copy(update={"malware_scanner_mode": "disabled"}))
    ) as client:
        client.app.state.resources.scanner = UnavailableScanner()
        owner, _ = _account(client, "hash.owner")
        member, _ = _account(client, "hash.member")
        _, channel = _community(client, owner, member)
        data = b"\x00\xffopaque hash mismatch"
        prepared = _prepare(
            client,
            owner,
            channel,
            data,
            filename="arbitrary.bin",
            content_type="application/octet-stream",
            checksum="0" * 64,
        ).json()
        assert _upload(prepared, data, "arbitrary.bin", "application/octet-stream") in {200, 204}
        completed = client.post(
            f"/api/v1/uploads/{prepared['id']}/complete", headers=authorization(owner), json={}
        )
        assert completed.status_code == 422
        assert completed.json()["error"]["code"] == "checksum_mismatch"
        metadata = client.get(
            f"/api/v1/uploads/{prepared['id']}", headers=authorization(owner)
        ).json()
        assert metadata["state"] == "rejected" and metadata["download_path"] is None
