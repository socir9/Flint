from __future__ import annotations

import asyncio
import contextlib
import hashlib
import shutil
import tempfile
import threading
from collections.abc import Generator
from dataclasses import dataclass
from pathlib import Path
from typing import BinaryIO

from orbitchat.adapters.storage import StorageResponse
from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ApiError
from orbitchat.core.metrics import HttpMetrics

_reservation_lock = threading.Lock()
_reservations: dict[Path, tuple[int, int]] = {}


@contextlib.contextmanager
def reserve_spool(
    size: int, settings: Settings, metrics: HttpMetrics | None = None
) -> Generator[None]:
    """Reserve completion capacity through publication, including cancellation cleanup.

    This local/free-space guard complements the shared PostgreSQL admission
    leases used by the HTTP service. Filesystem quotas remain the hard disk bound.
    """
    directory = (settings.upload_spool_directory or Path(tempfile.gettempdir())).resolve()
    with _reservation_lock:
        active, reserved = _reservations.get(directory, (0, 0))
        try:
            free = shutil.disk_usage(directory).free
            if metrics is not None:
                metrics.gauge("upload_spool_free_bytes", free)
        except OSError as exc:
            raise ApiError(503, "storage_unavailable", "Upload spool is unavailable") from exc
        if (
            active >= settings.upload_spool_max_concurrent
            or (
                settings.upload_spool_max_bytes
                and reserved + size > settings.upload_spool_max_bytes
            )
            or free - reserved - size < settings.upload_spool_min_free_bytes
        ):
            if metrics is not None:
                metrics.increment("upload_spool_rejections_total")
            raise ApiError(
                503,
                "storage_unavailable",
                "Upload spool capacity is temporarily unavailable",
                headers={"Retry-After": "5"},
            )
        _reservations[directory] = (active + 1, reserved + size)
        if metrics is not None:
            metrics.increment("upload_spool_active")
            metrics.increment("upload_spool_reserved_bytes", size)
    try:
        yield
    finally:
        with _reservation_lock:
            if metrics is not None:
                metrics.increment("upload_spool_active", -1)
                metrics.increment("upload_spool_reserved_bytes", -size)
            active, reserved = _reservations[directory]
            if active == 1:
                del _reservations[directory]
            else:
                _reservations[directory] = (active - 1, reserved - size)


@dataclass(frozen=True, slots=True)
class UploadSpool:
    file: BinaryIO
    size: int
    checksum: str


def _copy_response(
    response: StorageResponse,
    expected_size: int,
    stop: threading.Event,
    directory: Path | None,
    min_free_bytes: int,
) -> UploadSpool:
    output: BinaryIO | None = None
    try:
        # Successful return transfers this handle to completion; a local context would close it.
        output = tempfile.TemporaryFile(mode="w+b", dir=directory)  # noqa: SIM115
        digest = hashlib.sha256()
        size = 0
        next_space_check = 0
        while not stop.is_set():
            chunk = response.read(min(64 * 1024, expected_size + 1 - size))
            if not chunk:
                break
            if min_free_bytes and size >= next_space_check:
                if shutil.disk_usage(directory or tempfile.gettempdir()).free < min_free_bytes:
                    raise OSError("upload spool free-space reserve exhausted")
                next_space_check = size + 8 * 1024 * 1024
            output.write(chunk)
            digest.update(chunk)
            size += len(chunk)
            if size > expected_size:
                break
        if stop.is_set():
            raise OSError("upload verification cancelled")
        output.flush()
        output.seek(0)
        return UploadSpool(output, size, digest.hexdigest())
    except BaseException:
        if output is not None:
            output.close()
        raise
    finally:
        with contextlib.suppress(OSError, RuntimeError):
            response.close()
        with contextlib.suppress(OSError, RuntimeError):
            response.release_conn()


async def spool_response(
    response: StorageResponse,
    expected_size: int,
    *,
    directory: Path | None = None,
    min_free_bytes: int = 0,
) -> UploadSpool:
    """Hash and spool one bounded chunk at a time; cancellation never closes a worker's file."""
    stop = threading.Event()
    worker = asyncio.create_task(
        asyncio.to_thread(_copy_response, response, expected_size, stop, directory, min_free_bytes)
    )
    try:
        return await asyncio.shield(worker)
    except asyncio.CancelledError:
        stop.set()
        with contextlib.suppress(OSError, RuntimeError):
            spool = await finish_owned_task(worker)
            spool.file.close()
        raise
