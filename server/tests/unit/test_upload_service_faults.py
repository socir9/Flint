from __future__ import annotations

import io
from datetime import UTC, datetime, timedelta
from types import SimpleNamespace
from typing import Any, cast

import pytest
from minio.error import S3Error

from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import StorageObject, UploadPurpose, UploadState
from orbitchat.uploads.scanner import ClamAVScanner, ScanResult, ScanStatus
from orbitchat.uploads.schemas import UploadCompleteRequest, UploadPrepareRequest
from orbitchat.uploads.service import UploadService
from orbitchat.uploads.spool import UploadSpool, spool_response


class RecordingSession:
    def __init__(self) -> None:
        self.commits = 0
        self.closes = 0

    async def commit(self) -> None:
        self.commits += 1

    async def close(self) -> None:
        self.closes += 1

    async def get(self, *_args: object) -> None:
        # This legacy-only fixture has no protocol-v2 transfer row.
        return None


class Response:
    def __init__(self, chunks: list[bytes]) -> None:
        self.chunks = chunks
        self.closed = False
        self.released = False

    def read(self, _amount: int | None = None) -> bytes:
        return self.chunks.pop(0) if self.chunks else b""

    def close(self) -> None:
        self.closed = True

    def release_conn(self) -> None:
        self.released = True


def s3_error(code: str) -> S3Error:
    return S3Error(cast(Any, None), code, "fault", "resource", "request", "host")


def upload(*, expected_size: int = 3) -> StorageObject:
    now = datetime.now(UTC)
    return StorageObject(
        id=uuid7(),
        owner_id=uuid7(),
        server_id=None,
        scope_key=f"d:{uuid7()}",
        bucket="orbitchat",
        object_key=f"uploads/{uuid7().hex}",
        display_filename="fault.txt",
        claimed_content_type="text/plain",
        detected_content_type=None,
        expected_size=expected_size,
        actual_size=None,
        expected_checksum_sha256="0" * 64,
        actual_checksum_sha256=None,
        state=UploadState.PENDING,
        purpose=UploadPurpose.ATTACHMENT,
        created_at=now,
        expires_at=now + timedelta(minutes=1),
        completed_at=None,
        deleted_at=None,
        scan_result=None,
        image_width=None,
        image_height=None,
        audio_duration_ms=None,
        audio_codec=None,
        waveform=None,
    )


def service(session: RecordingSession, storage: object) -> UploadService:
    return UploadService(
        cast(Any, session), cast(Any, storage), cast(Any, None), Settings(environment="test")
    )


async def test_storage_stat_and_get_failures_have_distinct_safe_errors() -> None:
    class StatDenied:
        async def stat(self, _key: str) -> object:
            raise s3_error("AccessDenied")

    session = RecordingSession()
    with pytest.raises(ApiError) as stat_error:
        await service(session, StatDenied())._verified_file(upload())
    assert stat_error.value.status_code == 503
    assert stat_error.value.code == "storage_unavailable"
    assert session.commits == 0

    class GetUnavailable:
        async def stat(self, _key: str) -> object:
            return SimpleNamespace(size=3)

        async def get(self, _key: str) -> object:
            raise OSError("deterministic download failure")

    with pytest.raises(ApiError) as get_error:
        await service(session, GetUnavailable())._verified_file(upload())
    assert get_error.value.status_code == 503
    assert get_error.value.code == "storage_unavailable"
    assert session.commits == 0


async def test_short_storage_stream_is_rejected_and_physically_deleted(monkeypatch: Any) -> None:
    response = Response([b"ab", b""])

    class ShortStorage:
        def __init__(self) -> None:
            self.deleted: list[str] = []

        async def stat(self, _key: str) -> object:
            return SimpleNamespace(size=3)

        async def get(self, _key: str) -> Response:
            return response

        async def delete(self, key: str) -> None:
            self.deleted.append(key)

    storage = ShortStorage()
    session = RecordingSession()
    row = upload()
    instance = service(session, storage)

    async def owned(*_args: object) -> StorageObject:
        return row

    monkeypatch.setattr(instance, "_owned_for_update", owned)
    context = cast(
        AuthContext,
        SimpleNamespace(user=SimpleNamespace(id=row.owner_id), session=SimpleNamespace(id=uuid7())),
    )

    with pytest.raises(ApiError) as captured:
        await instance.complete(context, row.id, UploadCompleteRequest(), "short-stream")

    assert captured.value.status_code == 422
    assert captured.value.code == "size_mismatch"
    assert row.state is UploadState.REJECTED
    assert row.scan_result == "size_mismatch"
    assert row.actual_size == 2
    assert row.deleted_at is not None
    assert storage.deleted == [row.object_key]
    assert session.commits == 3
    assert session.closes == 1
    assert response.closed and response.released


async def test_bounded_read_stops_after_overflow_and_always_releases_response() -> None:
    response = Response([b"four", b"must-not-be-read"])

    spool = await spool_response(response, expected_size=3)
    try:
        assert spool.file.read() == b"four"
        assert spool.size == 4
    finally:
        spool.file.close()
    assert response.chunks == [b"must-not-be-read"]
    assert response.closed and response.released


async def test_physical_delete_distinguishes_missing_denied_and_transport_failures() -> None:
    class DeleteStorage:
        def __init__(self, error: BaseException) -> None:
            self.error = error

        async def delete(self, _key: str) -> None:
            raise self.error

    missing_session = RecordingSession()
    missing = upload()
    assert await service(missing_session, DeleteStorage(s3_error("NoSuchKey")))._delete_physical(
        missing
    )
    assert missing.deleted_at is not None
    assert missing_session.commits == 1

    for error in (s3_error("AccessDenied"), OSError("storage offline")):
        failure_session = RecordingSession()
        retained = upload()
        assert not await service(failure_session, DeleteStorage(error))._delete_physical(retained)
        assert retained.deleted_at is None
        assert failure_session.commits == 0


async def test_service_rejects_missing_upload_target_even_beyond_schema_boundary() -> None:
    payload = cast(
        UploadPrepareRequest,
        SimpleNamespace(channel_id=None, conversation_id=None, purpose=UploadPurpose.ATTACHMENT),
    )
    auth = cast(AuthContext, SimpleNamespace(user=SimpleNamespace(id=uuid7())))

    with pytest.raises(ApiError) as captured:
        await service(RecordingSession(), object())._target_scope(auth, payload)

    assert captured.value.status_code == 422
    assert captured.value.code == "upload_target_required"


@pytest.mark.parametrize("failure", ["capacity", "unverified", "offline", "malware"])
async def test_avatar_scan_refuses_before_decoder_even_with_size_exception(
    monkeypatch: Any, failure: str
) -> None:
    session = RecordingSession()
    row = upload()
    row.purpose = UploadPurpose.AVATAR
    instance = service(session, object())
    instance.settings = Settings(
        environment="test", allow_unscanned_large_uploads=True, malware_scanner_mode="clamav"
    )
    output = io.BytesIO(b"an image decoder must not see these bytes")

    class OfflineScanner:
        async def ping(self) -> None:
            return None

        async def scan(self, _data: object) -> ScanResult:
            raise ConnectionError("scanner offline")

    class MalwareScanner(OfflineScanner):
        async def scan(self, _data: object) -> ScanResult:
            return ScanResult(ScanStatus.INFECTED, "infected:test")

    instance.scanner = {
        "capacity": ClamAVScanner(
            "unreachable.invalid", 3310, 1, capacity_bytes=1, limits_verified=True
        ),
        "unverified": ClamAVScanner("unreachable.invalid", 3310, 1),
        "offline": OfflineScanner(),
        "malware": MalwareScanner(),
    }[failure]

    async def owned(*_args: object) -> StorageObject:
        return row

    async def verified(*_args: object) -> UploadSpool:
        return UploadSpool(output, len(output.getvalue()), "0" * 64)

    async def reject(upload: StorageObject, reason: str) -> None:
        upload.state = UploadState.REJECTED
        upload.scan_result = reason

    def forbidden_decoder(*_args: object) -> None:
        pytest.fail("avatar decoder ran before scanner refusal")

    monkeypatch.setattr(instance, "_owned_for_update", owned)
    monkeypatch.setattr(instance, "_verified_file", verified)
    monkeypatch.setattr(instance, "_reject", reject)
    monkeypatch.setattr("orbitchat.uploads.service.inspect_upload_file", forbidden_decoder)
    context = cast(
        AuthContext,
        SimpleNamespace(user=SimpleNamespace(id=row.owner_id), session=SimpleNamespace(id=uuid7())),
    )
    with pytest.raises(ApiError) as captured:
        await instance.complete(context, row.id, UploadCompleteRequest(), "avatar-preflight")
    assert (
        captured.value.code
        == {
            "capacity": "scanner_limit_exceeded",
            "unverified": "scanner_unavailable",
            "offline": "scanner_unavailable",
            "malware": "malware_detected",
        }[failure]
    )
    assert row.state is (UploadState.REJECTED if failure == "malware" else UploadState.QUARANTINED)
    assert output.closed
    assert session.closes == 1
