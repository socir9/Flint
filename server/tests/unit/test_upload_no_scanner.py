from __future__ import annotations

import hashlib
import io
import tracemalloc
from types import SimpleNamespace
from typing import Any, BinaryIO, cast

import pytest
from fastapi import Request, Response

from orbitchat.api.health import EXPECTED_MIGRATION_REVISION, ready
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import UploadPurpose, UploadState
from orbitchat.uploads.scanner import ScanStatus, create_scanner
from orbitchat.uploads.schemas import UploadCompleteRequest, UploadPrepareRequest
from orbitchat.uploads.service import UploadService
from orbitchat.uploads.validation import inspect_upload_file, validate_claim
from tests.unit.test_config import _canonical_production_settings
from tests.unit.test_upload_service_faults import RecordingSession, upload
from tests.unit.test_upload_streaming import GeneratedResponse


class UnavailableScanner:
    async def ping(self) -> None:
        pytest.fail("disabled policy must not contact a scanner during readiness")

    async def scan(self, _source: object) -> None:
        pytest.fail("disabled policy must not send file bytes to a scanner")


def test_empty_attachment_has_a_valid_preparation_but_empty_media_is_rejected() -> None:
    from pydantic import ValidationError

    payload = {
        "filename": "empty",
        "content_type": "application/octet-stream",
        "size": 0,
        "checksum_sha256": hashlib.sha256(b"").hexdigest(),
        "purpose": "attachment",
        "conversation_id": str(uuid7()),
    }
    assert UploadPrepareRequest.model_validate(payload).size == 0
    for purpose in ("avatar", "voice_message"):
        with pytest.raises(ValidationError):
            UploadPrepareRequest.model_validate(
                {
                    **payload,
                    "purpose": purpose,
                    "conversation_id": None if purpose == "avatar" else payload["conversation_id"],
                }
            )


async def test_disabled_scanner_adapter_does_not_inspect_bytes_or_claim_clean() -> None:
    scanner = create_scanner(Settings())
    await scanner.ping()
    result = await scanner.scan(cast(BinaryIO, object()))
    assert result.status is ScanStatus.NOT_SCANNED and result.detail == "not_scanned"


def test_default_policy_starts_in_production_without_a_scanner() -> None:
    assert Settings().malware_scanner_mode == "disabled"
    settings = _canonical_production_settings(malware_scanner_mode="disabled")
    assert settings.environment == "production"


async def test_disabled_policy_readiness_has_no_scanner_dependency() -> None:
    class Dependency:
        async def ping(self) -> None:
            return None

        async def migration_revision(self) -> str:
            assert EXPECTED_MIGRATION_REVISION is not None
            return EXPECTED_MIGRATION_REVISION

    resources = SimpleNamespace(
        database=Dependency(),
        redis=Dependency(),
        storage=Dependency(),
        livekit=Dependency(),
        scanner=UnavailableScanner(),
    )
    request = cast(
        Request,
        SimpleNamespace(
            app=SimpleNamespace(
                state=SimpleNamespace(resources=resources, settings=Settings(environment="test"))
            )
        ),
    )
    response = Response()
    result = await ready(request, response)
    assert response.status_code == 200
    assert result.status == "ready"
    assert result.components is not None and "scanner" not in result.components


@pytest.mark.parametrize("content_type", ["application/zip", "text/html", "application/x-custom"])
def test_unknown_attachment_mime_is_an_opaque_download(content_type: str) -> None:
    assert validate_claim("arbitrary.ext", content_type, UploadPurpose.ATTACHMENT) == (
        "arbitrary.ext",
        "application/octet-stream",
    )


def test_mislabelled_attachment_media_is_downloadable_without_decoding() -> None:
    assert validate_claim("app.exe", "image/png", UploadPurpose.ATTACHMENT) == (
        "app.exe",
        "application/octet-stream",
    )
    result = inspect_upload_file(io.BytesIO(b"MZ\x00\xff"), "image/png", UploadPurpose.ATTACHMENT)
    assert result.content_type == "application/octet-stream"
    assert result.image_width is None


@pytest.mark.parametrize("initial_state", [UploadState.PENDING, UploadState.QUARANTINED])
async def test_large_completion_and_scanner_blocked_retry_use_disk_and_report_not_scanned(
    initial_state: UploadState,
) -> None:
    size = 101 * 1024 * 1024 + 17
    row = upload(expected_size=size)
    row.claimed_content_type = "application/octet-stream"
    row.state = initial_state
    row.scan_result = (
        "pending:old-scanner-attempt" if initial_state is UploadState.QUARANTINED else None
    )
    digest = hashlib.sha256()
    remaining = size
    while remaining:
        chunk = b"a" * min(64 * 1024, remaining)
        digest.update(chunk)
        remaining -= len(chunk)
    row.expected_checksum_sha256 = digest.hexdigest()
    response = GeneratedResponse(size)

    class Session(RecordingSession):
        async def scalar(self, _query: object) -> object:
            return row

        def add(self, _item: object) -> None:
            return None

    class Storage:
        published_hash = ""
        published_size = 0
        published_key = ""

        async def stat(self, _key: str) -> object:
            return SimpleNamespace(size=size)

        async def get(self, _key: str) -> GeneratedResponse:
            return response

        async def put_file(self, key: str, source: BinaryIO, length: int, mime: str) -> None:
            assert not isinstance(source, io.BytesIO)
            assert source.fileno() >= 0
            assert length == size and mime == "application/octet-stream"
            source.seek(0)
            actual = hashlib.sha256()
            while part := source.read(64 * 1024):
                actual.update(part)
                self.published_size += len(part)
            self.published_hash = actual.hexdigest()
            self.published_key = key

        async def delete(self, _key: str) -> None:
            return None

    storage = Storage()
    session = Session()
    instance = UploadService(
        cast(Any, session),
        cast(Any, storage),
        cast(Any, UnavailableScanner()),
        Settings(environment="test"),
    )
    context = cast(
        AuthContext,
        SimpleNamespace(user=SimpleNamespace(id=row.owner_id), session=SimpleNamespace(id=uuid7())),
    )
    tracemalloc.start()
    try:
        completed = await instance.complete(context, row.id, UploadCompleteRequest(), "no-scanner")
        _, peak = tracemalloc.get_traced_memory()
    finally:
        tracemalloc.stop()
    assert completed.state is UploadState.READY
    assert completed.scan_status == "not_scanned"
    assert completed.checksum_sha256 == digest.hexdigest() == storage.published_hash
    assert completed.actual_size == storage.published_size == size
    assert row.object_key == storage.published_key and row.object_key.startswith("verified/")
    assert response.closed and response.released
    assert response.maximum_read == 64 * 1024 and peak < 8 * 1024 * 1024
    assert session.closes == 1
