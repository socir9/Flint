from __future__ import annotations

import asyncio
import io
import struct
from typing import Any

import pytest

from orbitchat.uploads.playback import BLOCK_SIZE, PlaybackPlan, PlaybackReader, relocate_index


def atom(kind: bytes, data: bytes) -> bytes:
    return struct.pack(">I4s", len(data) + 8, kind) + data


def movie(offset: int, *, wide: bool = False) -> bytes:
    table = atom(
        b"co64" if wide else b"stco",
        b"\0" * 4 + struct.pack(">I", 1) + struct.pack(">Q" if wide else ">I", offset),
    )
    for kind in [b"stbl", b"minf", b"mdia", b"trak", b"moov"]:
        table = atom(kind, table)
    return table


class Response(io.BytesIO):
    def release_conn(self) -> None:
        pass


class Storage:
    def __init__(self, data: bytes) -> None:
        self.data = data
        self.reads: list[tuple[int, int]] = []

    async def get(self, key: str, *, offset: int = 0, length: int = 0) -> Response:
        self.reads.append((offset, length))
        return Response(self.data[offset : offset + length])


@pytest.mark.parametrize("wide", [False, True])
async def test_faststart_rewrites_index_and_preserves_all_media_bytes(wide: bool) -> None:
    header = atom(b"ftyp", b"isom\0\0\0\0")
    media = atom(b"mdat", b"actual-media" * 100)
    index = movie(len(header) + 8, wide=wide)
    trailer = atom(b"free", b"kept")
    original = header + media + index + trailer
    storage = Storage(original)
    reader = PlaybackReader(storage)  # type: ignore[arg-type]
    plan = await reader.plan("original", "sha", len(original))
    assert plan.mode == "faststart"
    assert sum(length for _, length in storage.reads) < len(original)
    transformed = await reader.block("original", plan, 0, len(original))
    assert (
        transformed
        == header + relocate_index(index, len(header), len(header + media)) + media + trailer
    )
    # The index points at the same payload after its move, including 64-bit tables.
    fmt, width = (">Q", 8) if wide else (">I", 4)
    position = struct.unpack_from(fmt, plan.index, len(plan.index) - width)[0]
    assert transformed[position : position + 12] == b"actual-media"
    for start in [0, len(header) - 2, len(header) + len(index) - 2, len(original) - 8]:
        length = min(17, len(original) - start)
        assert (
            await reader.block("original", plan, start, length)
            == transformed[start : start + length]
        )
    assert storage.data == original


@pytest.mark.parametrize(
    "signature", [b"\x1aE\xdf\xa3webm", b"RIFFavi", b"OggS", b"FLV", b"\x47ts"]
)
async def test_other_containers_offer_seekable_original_without_full_read(signature: bytes) -> None:
    data = signature + b"x" * (3 * BLOCK_SIZE)
    storage = Storage(data)
    reader = PlaybackReader(storage)  # type: ignore[arg-type]
    plan = await reader.plan("original", "sha", len(data))
    assert plan.mode == "range"
    assert sum(length for _, length in storage.reads) <= 16
    assert (
        await reader.block("original", plan, 2 * BLOCK_SIZE, 23)
        == data[2 * BLOCK_SIZE : 2 * BLOCK_SIZE + 23]
    )
    assert max(length for _, length in storage.reads) <= BLOCK_SIZE


async def test_already_faststart_and_fragmented_mp4_are_not_rewritten() -> None:
    for data in [
        atom(b"ftyp", b"isom") + movie(100) + atom(b"mdat", b"x"),
        atom(b"ftyp", b"isom") + atom(b"moof", b"fragment") + atom(b"mdat", b"x"),
    ]:
        reader = PlaybackReader(Storage(data))  # type: ignore[arg-type]
        assert (await reader.plan("original", "sha", len(data))).mode == "range"


def test_offset_overflow_and_unsupported_indexes_fall_back_without_corruption() -> None:
    with pytest.raises(ValueError, match="overflow"):
        relocate_index(movie(2**32 - 1), 0, 2**32)
    with pytest.raises(ValueError, match="native range"):
        relocate_index(atom(b"moov", atom(b"cmov", b"compressed")), 0, 100)
    with pytest.raises(ValueError):
        PlaybackPlan(4).pieces(3, 2)


async def test_playback_never_accepts_file_sized_block_allocations() -> None:
    reader = PlaybackReader(Storage(b"x"))  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="allocation"):
        await reader.block("original", PlaybackPlan(2 * BLOCK_SIZE), 0, BLOCK_SIZE + 1)


async def test_cold_index_io_does_not_block_cached_playback() -> None:
    entered, release = asyncio.Event(), asyncio.Event()

    class SlowStorage(Storage):
        async def get(self, key: str, *, offset: int = 0, length: int = 0) -> Response:
            if key == "slow":
                entered.set()
                await release.wait()
            return await super().get(key, offset=offset, length=length)

    data = b"not-a-movie" + b"x" * 64
    reader = PlaybackReader(SlowStorage(data))  # type: ignore[arg-type]
    cached = await reader.plan("cached", "sha", len(data))
    pending = asyncio.create_task(reader.plan("slow", "sha", len(data)))
    await entered.wait()
    try:
        assert await asyncio.wait_for(reader.plan("cached", "sha", len(data)), 0.5) is cached
    finally:
        release.set()
        await pending


@pytest.mark.parametrize("failure", ["header", "cancel"])
async def test_transcode_response_owns_process_before_first_body_chunk(failure: str) -> None:
    from orbitchat.api.uploads import PlaybackStreamingResponse
    from orbitchat.uploads.transcode import TranscodedStream

    slot = asyncio.Semaphore(1)
    await slot.acquire()
    process = await asyncio.create_subprocess_exec("sleep", "30", stdout=asyncio.subprocess.PIPE)
    stream = TranscodedStream(process, b"first", slot)
    response = PlaybackStreamingResponse(stream)
    entered = asyncio.Event()

    async def receive() -> Any:
        return {"type": "http.disconnect"}

    async def send(_message: Any) -> None:
        entered.set()
        if failure == "header":
            raise RuntimeError("Header send failed")
        await asyncio.Event().wait()

    task = asyncio.create_task(
        response({"type": "http", "asgi": {"spec_version": "2.4"}}, receive, send)
    )
    await entered.wait()
    if failure == "cancel":
        task.cancel()
        with pytest.raises(asyncio.CancelledError):
            await task
    else:
        with pytest.raises(RuntimeError, match="Header send"):
            await task
    assert process.returncode is not None
    await asyncio.wait_for(slot.acquire(), 1)
