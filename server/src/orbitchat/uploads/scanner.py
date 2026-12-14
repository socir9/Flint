from __future__ import annotations

import asyncio
import contextlib
import io
import struct
from dataclasses import dataclass
from enum import StrEnum
from typing import BinaryIO, Protocol

from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task


class ScanStatus(StrEnum):
    CLEAN = "clean"
    INFECTED = "infected"
    NOT_SCANNED_SIZE = "not_scanned_size"
    NOT_SCANNED = "not_scanned"


class ScanLimitExceeded(ConnectionError):
    """Known size incapacity; apply only the explicit, visibly unscanned-file policy."""


@dataclass(frozen=True, slots=True)
class ScanResult:
    status: ScanStatus
    detail: str


class MalwareScanner(Protocol):
    async def ping(self) -> None: ...

    async def scan(self, data: bytes | BinaryIO) -> ScanResult: ...


class DevelopmentAllowScanner:
    async def ping(self) -> None:
        return None

    async def scan(self, data: bytes | BinaryIO) -> ScanResult:
        del data
        return ScanResult(ScanStatus.CLEAN, "development_allow")


class DisabledScanner:
    async def ping(self) -> None:
        return None

    async def scan(self, data: bytes | BinaryIO) -> ScanResult:
        del data
        return ScanResult(ScanStatus.NOT_SCANNED, "not_scanned")


class ClamAVScanner:
    def __init__(
        self,
        host: str,
        port: int,
        timeout_seconds: float,
        *,
        capacity_bytes: int = 100 * 1024 * 1024,
        limits_verified: bool = False,
    ) -> None:
        self.host = host
        self.port = port
        self.timeout_seconds = timeout_seconds
        self.capacity_bytes = min(capacity_bytes or 2 * 1024**3 - 1, 2 * 1024**3 - 1)
        self.limits_verified = limits_verified

    async def ping(self) -> None:
        if not self.limits_verified:
            raise ConnectionError("ClamAV scan limits have not been verified")
        reply = await self._command(b"zVERSIONCOMMANDS\0")
        if b"INSTREAM" not in reply:
            raise ConnectionError("ClamAV does not advertise INSTREAM support")

    async def scan(self, data: bytes | BinaryIO) -> ScanResult:
        source = io.BytesIO(data) if isinstance(data, bytes) else data
        source.seek(0, io.SEEK_END)
        # libclamav cannot fully scan files >= 2 GiB, even with permissive daemon limits.
        size = source.tell()
        if size >= 2 * 1024**3:
            raise ScanLimitExceeded("ClamAV cannot fully inspect this object size")
        if not self.limits_verified:
            raise ConnectionError("ClamAV scan limits have not been verified")
        if size > self.capacity_bytes:
            raise ScanLimitExceeded("ClamAV cannot fully inspect this object size")
        source.seek(0)
        reader, writer = await asyncio.wait_for(
            asyncio.open_connection(self.host, self.port), timeout=self.timeout_seconds
        )
        try:
            writer.write(b"zINSTREAM\0")
            while chunk := await self._read_chunk(source):
                writer.write(struct.pack(">I", len(chunk)))
                writer.write(chunk)
                await asyncio.wait_for(writer.drain(), timeout=self.timeout_seconds)
            writer.write(struct.pack(">I", 0))
            await asyncio.wait_for(writer.drain(), timeout=self.timeout_seconds)
            reply = await asyncio.wait_for(reader.readuntil(b"\0"), timeout=self.timeout_seconds)
        except (
            OSError,
            TimeoutError,
            asyncio.IncompleteReadError,
            asyncio.LimitOverrunError,
        ) as exc:
            raise ConnectionError("ClamAV scan failed") from exc
        finally:
            writer.close()
            with contextlib.suppress(OSError, TimeoutError):
                await asyncio.wait_for(writer.wait_closed(), timeout=self.timeout_seconds)
        decoded = reply.rstrip(b"\0").decode("utf-8", "replace")
        if "size limit exceeded" in decoded.casefold() or any(
            f"Heuristics.Limits.Exceeded.{limit} FOUND" in decoded
            for limit in ("MaxFileSize", "MaxScanSize")
        ):
            raise ScanLimitExceeded("ClamAV did not fully inspect the object")
        if "Heuristics.Limits.Exceeded" in decoded:
            raise ConnectionError("ClamAV did not complete inspection")
        if decoded.endswith(" OK"):
            return ScanResult(ScanStatus.CLEAN, "clamav_clean")
        if decoded.endswith(" FOUND"):
            signature = decoded.rsplit(": ", 1)[-1].removesuffix(" FOUND")[:40]
            return ScanResult(ScanStatus.INFECTED, f"infected:{signature}")
        raise ConnectionError("ClamAV returned an indeterminate result")

    @staticmethod
    async def _read_chunk(source: BinaryIO) -> bytes:
        task = asyncio.create_task(asyncio.to_thread(source.read, 64 * 1024))
        try:
            return await asyncio.shield(task)
        except asyncio.CancelledError:
            with contextlib.suppress(OSError, ValueError):
                await finish_owned_task(task)
            raise

    async def _command(self, command: bytes) -> bytes:
        reader, writer = await asyncio.wait_for(
            asyncio.open_connection(self.host, self.port), timeout=self.timeout_seconds
        )
        try:
            writer.write(command)
            await asyncio.wait_for(writer.drain(), timeout=self.timeout_seconds)
            return await asyncio.wait_for(reader.readuntil(b"\0"), timeout=self.timeout_seconds)
        except (
            OSError,
            TimeoutError,
            asyncio.IncompleteReadError,
            asyncio.LimitOverrunError,
        ) as exc:
            raise ConnectionError("ClamAV compatibility check failed") from exc
        finally:
            writer.close()
            with contextlib.suppress(OSError, TimeoutError):
                await asyncio.wait_for(writer.wait_closed(), timeout=self.timeout_seconds)


def create_scanner(settings: Settings) -> MalwareScanner:
    if settings.malware_scanner_mode == "disabled":
        return DisabledScanner()
    if settings.malware_scanner_mode == "clamav":
        return ClamAVScanner(
            settings.clamav_host,
            settings.clamav_port,
            settings.clamav_timeout_seconds,
            capacity_bytes=min(
                value
                for value in (
                    settings.clamav_stream_max_bytes,
                    settings.clamav_max_file_bytes,
                    settings.clamav_max_scan_bytes,
                    2 * 1024**3 - 1,
                )
                if value
            ),
            limits_verified=settings.clamav_limits_verified,
        )
    return DevelopmentAllowScanner()
