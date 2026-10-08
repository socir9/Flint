from __future__ import annotations

import asyncio
import hashlib
import io
import tempfile
import threading
import tracemalloc
from types import SimpleNamespace
from typing import Any, BinaryIO, cast

import pytest
from PIL import Image

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import UploadPurpose, UploadState
from orbitchat.uploads.scanner import ClamAVScanner, ScanLimitExceeded
from orbitchat.uploads.schemas import upload_scan_status
from orbitchat.uploads.spool import spool_response
from orbitchat.uploads.validation import (
    FileBytes,
    UploadValidationError,
    inspect_upload_file,
)


class GeneratedResponse:
    def __init__(self, size: int) -> None:
        self.remaining = size
        self.maximum_read = 0
        self.closed = False
        self.released = False

    def read(self, amount: int | None = None) -> bytes:
        assert amount is not None and 0 < amount <= 64 * 1024
        self.maximum_read = max(self.maximum_read, amount)
        chunk = b"a" * min(amount, self.remaining)
        self.remaining -= len(chunk)
        return chunk

    def close(self) -> None:
        self.closed = True

    def release_conn(self) -> None:
        self.released = True


async def test_large_upload_spool_and_text_inspection_use_bounded_memory() -> None:
    size = 101 * 1024 * 1024 + 17
    response = GeneratedResponse(size)
    tracemalloc.start()
    try:
        spool = await spool_response(response, size)
        try:
            assert spool.size == size
            assert (
                inspect_upload_file(spool.file, "text/plain", UploadPurpose.ATTACHMENT).content_type
                == "text/plain"
            )
            digest = hashlib.sha256()
            spool.file.seek(0)
            while chunk := spool.file.read(64 * 1024):
                digest.update(chunk)
            assert spool.checksum == digest.hexdigest()
            _, peak = tracemalloc.get_traced_memory()
            assert peak < 8 * 1024 * 1024
        finally:
            spool.file.close()
    finally:
        tracemalloc.stop()
    assert response.maximum_read == 64 * 1024
    assert response.closed and response.released


async def test_spool_read_failure_closes_storage_and_temporary_file(monkeypatch: Any) -> None:
    output = io.BytesIO()
    monkeypatch.setattr("orbitchat.uploads.spool.tempfile.TemporaryFile", lambda **_: output)

    class BrokenResponse(GeneratedResponse):
        def read(self, amount: int | None = None) -> bytes:
            raise OSError("storage transport failed")

    response = BrokenResponse(10)
    with pytest.raises(OSError):
        await spool_response(response, 10)
    assert output.closed and response.closed and response.released


async def test_cancelled_spool_waits_for_its_worker_and_discards_partial_file(
    monkeypatch: Any,
) -> None:
    output = io.BytesIO()
    monkeypatch.setattr("orbitchat.uploads.spool.tempfile.TemporaryFile", lambda **_: output)
    entered = threading.Event()
    release = threading.Event()

    class PausedResponse(GeneratedResponse):
        def read(self, amount: int | None = None) -> bytes:
            entered.set()
            assert release.wait(5)
            return super().read(amount)

    response = PausedResponse(100)
    task = asyncio.create_task(spool_response(response, 100))
    assert await asyncio.to_thread(entered.wait, 5)
    task.cancel()
    await asyncio.sleep(0)
    assert not output.closed
    task.cancel()
    await asyncio.sleep(0)
    assert not output.closed
    release.set()
    with pytest.raises(asyncio.CancelledError):
        await task
    assert output.closed and response.closed and response.released


def test_text_validation_handles_split_utf8_and_invalid_tail_without_full_read() -> None:
    with tempfile.TemporaryFile("w+b") as source:
        source.write(b"a" * (64 * 1024 - 1) + "ą".encode() + b"z")
        assert (
            inspect_upload_file(source, "text/plain", UploadPurpose.ATTACHMENT).content_type
            == "text/plain"
        )
        source.seek(0, io.SEEK_END)
        source.write(b"\xff")
        with pytest.raises(UploadValidationError, match="do not match"):
            inspect_upload_file(source, "text/plain", UploadPurpose.ATTACHMENT)
        view = FileBytes(source)
        with pytest.raises(ValueError, match="bounded"):
            _ = view[:]


async def test_clamav_technical_capacity_is_not_reported_as_a_clean_scan() -> None:
    source = cast(BinaryIO, SimpleNamespace(seek=lambda *_: None, tell=lambda: 2 * 1024**3))
    with pytest.raises(ScanLimitExceeded):
        await ClamAVScanner("unreachable.invalid", 3310, 1).scan(source)


async def test_unverified_daemon_limits_fail_closed_instead_of_trusting_silent_ok() -> None:
    scanner = ClamAVScanner("unreachable.invalid", 3310, 1)
    with pytest.raises(ConnectionError, match="not been verified"):
        await scanner.ping()
    with pytest.raises(ConnectionError, match="not been verified") as error:
        await scanner.scan(io.BytesIO(b"valid file"))
    assert not isinstance(error.value, ScanLimitExceeded)


def test_application_size_policies_default_to_disabled_but_accept_operator_limits() -> None:
    settings = Settings(environment="test")
    assert settings.upload_max_bytes == settings.voice_max_bytes == 0
    assert settings.user_storage_quota_bytes == settings.server_storage_quota_bytes == 0
    configured = Settings(
        environment="test",
        upload_max_bytes=3 * 1024**3,
        voice_max_bytes=1024**3,
        user_storage_quota_bytes=10 * 1024**3,
        server_storage_quota_bytes=100 * 1024**3,
    )
    assert configured.upload_max_bytes > 100 * 1024 * 1024
    assert configured.user_storage_quota_bytes == 10 * 1024**3


def test_scan_provenance_never_upgrades_unknown_or_development_verdicts_to_clean() -> None:
    assert upload_scan_status(UploadState.READY, "clamav_clean") == "clean"
    assert upload_scan_status(UploadState.READY, "not_scanned_size") == "not_scanned_size"
    for verdict in (None, "development_allow", "unknown", "clean"):
        assert upload_scan_status(UploadState.READY, verdict) == "not_scanned"
    assert upload_scan_status(UploadState.QUARANTINED, "pending:123") == "pending"


def test_avatar_decoder_rejects_sparse_multigigabyte_chunk_with_bounded_allocation() -> None:
    from tests.unit.test_upload_validation import PNG_1X1

    with tempfile.TemporaryFile("w+b") as source:
        source.write(PNG_1X1[:33])  # Valid 1x1 IHDR, followed by a hostile IDAT length.
        source.write((2 * 1024**3 - 1).to_bytes(4, "big") + b"IDAT")
        source.truncate(2 * 1024**3 + 64)
        tracemalloc.start()
        try:
            with pytest.raises(UploadValidationError) as error:
                inspect_upload_file(source, "image/png", UploadPurpose.AVATAR)
            assert error.value.code == "avatar_invalid"
            assert tracemalloc.get_traced_memory()[1] < 8 * 1024 * 1024
        finally:
            tracemalloc.stop()
        assert not source.closed


def test_avatar_decoder_preserves_valid_large_original_and_rejects_changed_dimensions() -> None:
    import struct
    import zlib

    from tests.unit.test_upload_validation import PNG_1X1

    with tempfile.TemporaryFile("w+b") as source:
        with Image.new("RGBA", (1536, 1024), "#306080") as image:
            image.save(source, "PNG", compress_level=0)
        assert source.tell() > 5 * 1024 * 1024  # The old compressed-avatar cap is not reinstated.
        source.seek(0)
        before = hashlib.file_digest(source, "sha256").hexdigest()
        result = inspect_upload_file(source, "image/png", UploadPurpose.AVATAR)
        assert (result.image_width, result.image_height) == (1536, 1024)
        source.seek(0)
        assert hashlib.file_digest(source, "sha256").hexdigest() == before
        assert not source.closed

    header = b"IHDR" + struct.pack(">II", 5000, 5000) + PNG_1X1[24:29]
    duplicate = struct.pack(">I", 13) + header + struct.pack(">I", zlib.crc32(header))
    with io.BytesIO(PNG_1X1[:33] + duplicate + PNG_1X1[33:]) as source:
        with pytest.raises(UploadValidationError) as error:
            inspect_upload_file(source, "image/png", UploadPurpose.AVATAR)
        assert error.value.code == "avatar_invalid"


async def test_storage_read_and_stat_transport_failures_are_service_unavailable() -> None:
    from tests.unit.test_upload_service_faults import RecordingSession, service, upload

    class BrokenStat:
        async def stat(self, _key: str) -> object:
            raise OSError("transport")

    class BrokenRead(GeneratedResponse):
        def read(self, amount: int | None = None) -> bytes:
            raise OSError("transport")

    response = BrokenRead(3)

    class Storage:
        async def stat(self, _key: str) -> object:
            return SimpleNamespace(size=3)

        async def get(self, _key: str) -> GeneratedResponse:
            return response

    for storage in (BrokenStat(), Storage()):
        with pytest.raises(ApiError) as error:
            await service(RecordingSession(), storage)._verified_file(upload())
        assert error.value.status_code == 503
        assert error.value.code == "storage_unavailable"
    assert response.closed and response.released
