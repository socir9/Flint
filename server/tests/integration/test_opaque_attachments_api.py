from __future__ import annotations

import hashlib
from typing import BinaryIO

import pytest
from fastapi.testclient import TestClient

from orbitchat.uploads.scanner import ScanResult, ScanStatus
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community, _prepare, _upload

pytestmark = pytest.mark.integration


@pytest.mark.parametrize(
    ("filename", "data"),
    [
        ("archive.zip", b"PK\x03\x04opaque archive fixture\x00\xff"),
        ("program.exe", b"MZopaque executable fixture\x00\xff"),
        ("page.html", b"<html><script>never inline</script></html>"),
        ("README", b"arbitrary filename without extension\x00\xff"),
    ],
)
def test_opaque_attachment_roundtrip_is_private_unchanged_and_download_only(
    api_client: TestClient, filename: str, data: bytes
) -> None:
    owner, _ = _account(api_client, "opaque.owner")
    member, _ = _account(api_client, "opaque.member")
    outsider, _ = _account(api_client, "opaque.outsider")
    _, channel = _community(api_client, owner, member)
    prepared = _prepare(
        api_client, owner, channel, data, filename=filename, content_type="application/octet-stream"
    )
    assert prepared.status_code == 201, prepared.text
    upload = prepared.json()
    assert _upload(upload, data, filename, "application/octet-stream") in {200, 204}
    assert (
        api_client.get(
            f"/api/v1/uploads/{upload['id']}/content", headers=authorization(owner)
        ).status_code
        == 404
    )
    completed = api_client.post(
        f"/api/v1/uploads/{upload['id']}/complete", headers=authorization(owner), json={}
    )
    assert completed.status_code == 200, completed.text
    metadata = completed.json()
    assert metadata["state"] == "ready"
    assert metadata["detected_content_type"] == "application/octet-stream"
    assert metadata["checksum_sha256"] == hashlib.sha256(data).hexdigest()
    assert metadata["actual_size"] == len(data)
    assert metadata["image_width"] is None and metadata["image_height"] is None
    assert metadata["voice"] is None
    assert (
        metadata["scan_status"] == "not_scanned"
    )  # Development scanner never claims ClamAV clean.
    message = api_client.post(
        f"/api/v1/channels/{channel}/messages",
        headers={**authorization(owner), "Idempotency-Key": "opaque-attachment"},
        json={"attachment_ids": [upload["id"]]},
    )
    assert message.status_code == 201, message.text
    assert message.json()["attachments"][0]["content_type"] == "application/octet-stream"
    for token in (owner, member):
        downloaded = api_client.get(metadata["download_path"], headers=authorization(token))
        assert downloaded.status_code == 200
        assert downloaded.content == data
        assert downloaded.headers["content-type"] == "application/octet-stream"
        assert downloaded.headers["content-disposition"].startswith("attachment;")
        assert downloaded.headers["x-content-type-options"] == "nosniff"
    for suffix in ("", "/content"):
        denied = api_client.get(
            f"/api/v1/uploads/{upload['id']}{suffix}", headers=authorization(outsider)
        )
        assert denied.status_code == 404


@pytest.mark.parametrize(
    ("failure", "status", "code", "state"),
    [
        ("checksum", 422, "checksum_mismatch", "rejected"),
        ("offline", 503, "scanner_unavailable", "quarantined"),
        ("infected", 422, "malware_detected", "rejected"),
    ],
)
def test_opaque_attachment_keeps_hash_and_scanner_failures_closed(
    api_client: TestClient, failure: str, status: int, code: str, state: str
) -> None:
    owner, _ = _account(api_client, "opaque.owner")
    member, _ = _account(api_client, "opaque.member")
    _, channel = _community(api_client, owner, member)
    data = b"opaque synthetic scanner fixture\x00\xff"
    prepared = _prepare(
        api_client,
        owner,
        channel,
        data,
        filename="model.gguf",
        content_type="application/octet-stream",
        checksum="0" * 64 if failure == "checksum" else None,
    )
    assert prepared.status_code == 201, prepared.text
    upload = prepared.json()
    assert _upload(upload, data, "model.gguf", "application/octet-stream") in {200, 204}
    resources = api_client.app.state.resources
    previous = resources.scanner
    scanned = []

    class ControlledScanner:
        async def scan(self, source: bytes | BinaryIO) -> ScanResult:
            if isinstance(source, bytes):
                body = source
            else:
                source.seek(0)
                body = source.read()  # Deliberately tiny synthetic fixture.
            scanned.append(body)
            if failure == "offline":
                raise ConnectionError("synthetic scanner outage")
            return ScanResult(ScanStatus.INFECTED, "synthetic_detection")

    resources.scanner = ControlledScanner()
    try:
        result = api_client.post(
            f"/api/v1/uploads/{upload['id']}/complete", headers=authorization(owner), json={}
        )
        assert result.status_code == status, result.text
        assert result.json()["error"]["code"] == code
        assert scanned == ([] if failure == "checksum" else [data])
        metadata = api_client.get(f"/api/v1/uploads/{upload['id']}", headers=authorization(owner))
        assert metadata.json()["state"] == state
        assert metadata.json()["scan_status"] != "clean"
        assert (
            api_client.get(
                f"/api/v1/uploads/{upload['id']}/content", headers=authorization(owner)
            ).status_code
            == 404
        )
    finally:
        resources.scanner = previous
