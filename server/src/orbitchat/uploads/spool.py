from __future__ import annotations

import asyncio
import contextlib
import hashlib
import tempfile
import threading
from dataclasses import dataclass
from pathlib import Path
from typing import BinaryIO

from orbitchat.adapters.storage import StorageResponse
from orbitchat.core.async_io import finish_owned_task


@dataclass(frozen=True, slots=True)
class UploadSpool:
    file: BinaryIO
    size: int
    checksum: str


def _copy_response(
    response: StorageResponse, expected_size: int, stop: threading.Event, directory: Path | None
) -> UploadSpool:
    output: BinaryIO | None = None
    try:
        # Successful return transfers this handle to completion; a local context would close it.
        output = tempfile.TemporaryFile(mode="w+b", dir=directory)  # noqa: SIM115
        digest = hashlib.sha256()
        size = 0
        while not stop.is_set():
            chunk = response.read(min(64 * 1024, expected_size + 1 - size))
            if not chunk:
                break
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
    response: StorageResponse, expected_size: int, *, directory: Path | None = None
) -> UploadSpool:
    """Hash and spool one bounded chunk at a time; cancellation never closes a worker's file."""
    stop = threading.Event()
    worker = asyncio.create_task(
        asyncio.to_thread(_copy_response, response, expected_size, stop, directory)
    )
    try:
        return await asyncio.shield(worker)
    except asyncio.CancelledError:
        stop.set()
        with contextlib.suppress(OSError, RuntimeError):
            spool = await finish_owned_task(worker)
            spool.file.close()
        raise
