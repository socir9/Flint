from __future__ import annotations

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
from orbitchat.uploads.schemas import UploadPrepareRequest
from orbitchat.uploads.service import UploadService


class RecordingSession:
    def __init__(self) -> None:
        self.commits = 0

    async def commit(self) -> None:
        self.commits += 1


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
        await service(session, StatDenied())._verified_bytes(upload())
    assert stat_error.value.status_code == 503
    assert stat_error.value.code == "storage_unavailable"
    assert session.commits == 0

    class GetUnavailable:
        async def stat(self, _key: str) -> object:
            return SimpleNamespace(size=3)

        async def get(self, _key: str) -> object:
            raise OSError("deterministic download failure")

    with pytest.raises(ApiError) as get_error:
        await service(session, GetUnavailable())._verified_bytes(upload())
    assert get_error.value.status_code == 503
    assert get_error.value.code == "storage_unavailable"
    assert session.commits == 0


async def test_short_storage_stream_is_rejected_and_physically_deleted() -> None:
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

    with pytest.raises(ApiError) as captured:
        await service(session, storage)._verified_bytes(row)

    assert captured.value.status_code == 422
    assert captured.value.code == "size_mismatch"
    assert row.state is UploadState.REJECTED
    assert row.scan_result == "size_mismatch"
    assert row.actual_size == 2
    assert row.deleted_at is not None
    assert storage.deleted == [row.object_key]
    assert session.commits == 2
    assert response.closed and response.released


async def test_bounded_read_stops_after_overflow_and_always_releases_response() -> None:
    response = Response([b"four", b"must-not-be-read"])

    data = await UploadService._read_bounded(response, expected_size=3)

    assert data == b"four"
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
