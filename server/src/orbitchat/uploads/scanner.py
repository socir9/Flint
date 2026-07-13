from __future__ import annotations

import asyncio
import contextlib
import struct
from dataclasses import dataclass
from enum import StrEnum
from typing import Protocol

from orbitchat.config import Settings


class ScanStatus(StrEnum):
    CLEAN = "clean"
    INFECTED = "infected"


@dataclass(frozen=True, slots=True)
class ScanResult:
    status: ScanStatus
    detail: str


class MalwareScanner(Protocol):
    async def ping(self) -> None: ...

    async def scan(self, data: bytes) -> ScanResult: ...


class DevelopmentAllowScanner:
    async def ping(self) -> None:
        return None

    async def scan(self, data: bytes) -> ScanResult:
        del data
        return ScanResult(ScanStatus.CLEAN, "development_allow")


class ClamAVScanner:
    def __init__(self, host: str, port: int, timeout_seconds: float) -> None:
        self.host = host
        self.port = port
        self.timeout_seconds = timeout_seconds

    async def ping(self) -> None:
        reply = await self._command(b"zVERSIONCOMMANDS\0")
        if b"INSTREAM" not in reply:
            raise ConnectionError("ClamAV does not advertise INSTREAM support")

    async def scan(self, data: bytes) -> ScanResult:
        reader, writer = await asyncio.wait_for(
            asyncio.open_connection(self.host, self.port), timeout=self.timeout_seconds
        )
        try:
            writer.write(b"zINSTREAM\0")
            for position in range(0, len(data), 64 * 1024):
                chunk = data[position : position + 64 * 1024]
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
        if decoded.endswith(" OK"):
            return ScanResult(ScanStatus.CLEAN, "clamav_clean")
        if decoded.endswith(" FOUND"):
            signature = decoded.rsplit(": ", 1)[-1].removesuffix(" FOUND")[:40]
            return ScanResult(ScanStatus.INFECTED, f"infected:{signature}")
        raise ConnectionError("ClamAV returned an indeterminate result")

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
    if settings.malware_scanner_mode == "clamav":
        return ClamAVScanner(
            settings.clamav_host,
            settings.clamav_port,
            settings.clamav_timeout_seconds,
        )
    return DevelopmentAllowScanner()
