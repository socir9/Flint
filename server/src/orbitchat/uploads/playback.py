"""Bounded, authenticated random access and lossless virtual MP4 faststart.

Only the small movie index is rewritten in RAM. Original objects, their checksums
and download URLs never change. Other containers use native byte-range seeking.
"""

from __future__ import annotations

import asyncio
import hashlib
import struct
from collections import OrderedDict
from dataclasses import dataclass

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.core.async_io import finish_owned_task

BLOCK_SIZE = 1024 * 1024
INDEX_LIMIT = 8 * BLOCK_SIZE
CACHE_LIMIT = 32 * BLOCK_SIZE


@dataclass(frozen=True)
class PlaybackPlan:
    size: int
    insert: int = 0
    previous: int = 0
    index: bytes = b""

    @property
    def mode(self) -> str:
        return "faststart" if self.index else "range"

    def pieces(self, start: int, length: int) -> list[tuple[int, int] | bytes]:
        if start < 0 or length < 0 or start + length > self.size:
            raise ValueError("Playback range outside object")
        if not self.index:
            return [(start, length)] if length else []
        count = len(self.index)
        # (virtual offset, length, original offset; None denotes the RAM index)
        spans = [
            (0, self.insert, 0),
            (self.insert, count, None),
            (self.insert + count, self.previous - self.insert, self.insert),
            (self.previous + count, self.size - self.previous - count, self.previous + count),
        ]
        result: list[tuple[int, int] | bytes] = []
        for offset, size, original in spans:
            first, last = max(start, offset), min(start + length, offset + size)
            if first < last:
                relative = first - offset
                result.append(
                    self.index[relative : relative + last - first]
                    if original is None
                    else (original + relative, last - first)
                )
        return result


def _atom(data: bytes | bytearray, offset: int, end: int) -> tuple[bytes, int, int]:
    if offset + 8 > end:
        raise ValueError("Truncated atom")
    size, kind = struct.unpack_from(">I4s", data, offset)
    header = 8
    if size == 1:
        if offset + 16 > end:
            raise ValueError("Truncated extended atom")
        size, header = struct.unpack_from(">Q", data, offset + 8)[0], 16
    elif size == 0:
        size = end - offset
    if size < header or offset + size > end:
        raise ValueError("Invalid atom size")
    return kind, size, header


def relocate_index(index: bytes, insert: int, previous: int) -> bytes:
    output = bytearray(index)
    count = len(index)
    containers = {b"moov", b"trak", b"mdia", b"minf", b"stbl"}

    def visit(start: int, end: int, depth: int) -> None:
        if depth > 8:
            raise ValueError("Atom nesting limit")
        while start < end:
            kind, size, header = _atom(output, start, end)
            payload, limit = start + header, start + size
            if kind in {b"cmov", b"mvex", b"saio", b"iloc"}:
                raise ValueError("Index requires native range seeking")
            if kind in containers:
                visit(payload, limit, depth + 1)
            elif kind in {b"stco", b"co64"}:
                width, fmt = (4, ">I") if kind == b"stco" else (8, ">Q")
                if payload + 8 > limit:
                    raise ValueError("Truncated chunk offsets")
                entries = struct.unpack_from(">I", output, payload + 4)[0]
                if payload + 8 + entries * width != limit:
                    raise ValueError("Invalid chunk offsets")
                for entry in range(payload + 8, limit, width):
                    offset = struct.unpack_from(fmt, output, entry)[0]
                    if previous <= offset < previous + count:
                        raise ValueError("Chunk overlaps movie index")
                    if insert <= offset < previous:
                        offset += count
                    if offset >= 1 << (width * 8):
                        raise ValueError("Offset overflow requires native range seeking")
                    struct.pack_into(fmt, output, entry, offset)
            start = limit

    visit(0, len(output), 0)
    return bytes(output)


class PlaybackReader:
    def __init__(self, storage: StorageAdapter) -> None:
        self.storage = storage
        self._plans: OrderedDict[tuple[str, str], PlaybackPlan] = OrderedDict()
        self._lock = asyncio.Lock()
        self._readers = asyncio.Semaphore(4)
        self._builders = asyncio.Semaphore(2)
        self._build_locks = [asyncio.Lock() for _ in range(32)]

    async def read(self, key: str, start: int, length: int) -> bytes:
        if not 0 < length <= INDEX_LIMIT:
            raise ValueError("Playback allocation limit")
        async with self._readers:
            response = await self.storage.get(key, offset=start, length=length)

            def receive() -> bytes:
                try:
                    result = bytearray()
                    while len(result) < length:
                        chunk = response.read(min(BLOCK_SIZE, length - len(result)))
                        if not chunk:
                            raise OSError("Truncated playback range")
                        result.extend(chunk)
                    return bytes(result)
                finally:
                    try:
                        response.close()
                    finally:
                        response.release_conn()

            task = asyncio.create_task(asyncio.to_thread(receive))
            try:
                return await asyncio.shield(task)
            except asyncio.CancelledError:
                await finish_owned_task(task)
                raise

    async def plan(self, key: str, checksum: str, size: int) -> PlaybackPlan:
        # Callers must authorize READY access before consulting this cache.
        identity = (key, checksum)
        async with self._lock:
            cached = self._plans.get(identity)
            if cached is not None:
                self._plans.move_to_end(identity)
                return cached
        # Bounded striped locks deduplicate builds without an unbounded lock map.
        # Storage I/O never holds the cache lock used by already-playing viewers.
        async with self._build_locks[hash(identity) % len(self._build_locks)]:
            async with self._lock:
                cached = self._plans.get(identity)
                if cached is not None:
                    self._plans.move_to_end(identity)
                    return cached
            async with self._builders:
                plan = await self._plan(key, size)
            async with self._lock:
                self._plans[identity] = plan
                while (
                    len(self._plans) > 128
                    or sum(len(p.index) for p in self._plans.values()) > CACHE_LIMIT
                ):
                    self._plans.popitem(last=False)
            return plan

    async def _plan(self, key: str, size: int) -> PlaybackPlan:
        native = PlaybackPlan(size)
        if size < 16:
            return native
        offset, first_data, movie = 0, None, None
        try:
            for _ in range(256):
                if offset == size:
                    break
                header = await self.read(key, offset, min(16, size - offset))
                length, kind = struct.unpack_from(">I4s", header)
                if offset == 0 and kind not in {b"ftyp", b"moov", b"mdat", b"wide", b"free"}:
                    return native
                length = (
                    struct.unpack_from(">Q", header, 8)[0]
                    if length == 1
                    else length or size - offset
                )
                if length < 8 or offset + length > size:
                    return native
                if kind in {b"moof", b"sidx", b"mfra"}:
                    return native
                if kind == b"mdat" and first_data is None:
                    first_data = offset
                if kind == b"moov":
                    if movie is not None:
                        return native
                    movie = (offset, length)
                offset += length
            if offset != size or movie is None or first_data is None:
                return native
            previous, length = movie
            if previous < first_data or length > INDEX_LIMIT:
                return native
            index = await self.read(key, previous, length)
            relocating = asyncio.create_task(
                asyncio.to_thread(relocate_index, index, first_data, previous)
            )
            try:
                moved = await asyncio.shield(relocating)
            except asyncio.CancelledError:
                await finish_owned_task(relocating)
                raise
            return PlaybackPlan(size, first_data, previous, moved)
        except (ValueError, struct.error):
            return native

    async def block(self, key: str, plan: PlaybackPlan, start: int, length: int) -> bytes:
        if not 0 < length <= BLOCK_SIZE:
            raise ValueError("Playback block allocation limit")
        result = bytearray()
        for piece in plan.pieces(start, length):
            result.extend(piece if isinstance(piece, bytes) else await self.read(key, *piece))
        return bytes(result)


def block_digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()
