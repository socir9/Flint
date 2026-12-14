"""Compatible fragmented MP4 fallback. No input/output media spool is created.

FFmpeg seeks the private immutable storage object directly; only bounded encoded
chunks cross the API. Closing a viewer kills and reaps its decoder.
"""

from __future__ import annotations

import asyncio
import json
from collections import OrderedDict
from collections.abc import AsyncIterator
from dataclasses import dataclass
from pathlib import PurePath
from typing import Any

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ApiError

SAFE_DEMUXERS = (
    "mov,matroska,webm,avi,mpeg,mpegts,mpegvideo,m4v,ogg,flv,asf,mp3,wav,flac,aac,aiff,amr"
)


@dataclass(frozen=True)
class MediaInfo:
    duration_ms: int
    compatible: bool


class TranscodedStream:
    def __init__(
        self, process: asyncio.subprocess.Process, first: bytes, slot: asyncio.Semaphore
    ) -> None:
        self.process = process
        self.first = first
        self.slot = slot
        self.closed = False
        self._closing: asyncio.Task[None] | None = None

    async def close(self) -> None:
        if self._closing is None:
            self._closing = asyncio.create_task(self._close())
        try:
            await asyncio.shield(self._closing)
        except asyncio.CancelledError:
            await finish_owned_task(self._closing)
            raise

    async def _close(self) -> None:
        if self.closed:
            return
        self.closed = True
        try:
            if self.process.returncode is None:
                self.process.kill()
            await self.process.wait()
        finally:
            self.slot.release()

    async def chunks(self) -> AsyncIterator[bytes]:
        try:
            yield self.first
            assert self.process.stdout is not None
            while chunk := await asyncio.wait_for(self.process.stdout.read(256 * 1024), 30):
                yield chunk
            if await self.process.wait() != 0:
                raise OSError("Compatible media decoder failed")
        finally:
            await self.close()


class PlaybackTranscoder:
    def __init__(self, storage: StorageAdapter) -> None:
        self.storage = storage
        self._slots = asyncio.Semaphore(2)
        self._probes = asyncio.Semaphore(2)
        self._cache: OrderedDict[str, MediaInfo] = OrderedDict()

    async def _url(self, key: str) -> str:
        return await self.storage.playback_url(key)

    @staticmethod
    def _input(url: str) -> list[str]:
        # Excludes file/pipe, playlists and external image references on input.
        return [
            "-max_alloc",
            "67108864",
            "-max_pixels",
            "16777216",
            "-threads",
            "2",
            "-v",
            "error",
            "-protocol_whitelist",
            "http,https,tcp,tls",
            "-format_whitelist",
            SAFE_DEMUXERS,
            "-rw_timeout",
            "15000000",
            "-i",
            url,
        ]

    async def info(self, key: str, filename: str) -> MediaInfo:
        if key in self._cache:
            self._cache.move_to_end(key)
            return self._cache[key]
        async with self._probes:
            try:
                process = await asyncio.create_subprocess_exec(
                    "ffprobe",
                    *self._input(await self._url(key)),
                    "-show_entries",
                    "format=duration:stream=codec_type,codec_name",
                    "-of",
                    "json",
                    stdout=asyncio.subprocess.PIPE,
                    stderr=asyncio.subprocess.DEVNULL,
                )
            except OSError as exc:
                raise ApiError(
                    503, "playback_decoder_unavailable", "Compatible playback is unavailable"
                ) from exc
            try:
                assert process.stdout is not None

                async def read_metadata() -> bytes:
                    output = bytearray()
                    assert process.stdout is not None
                    while chunk := await process.stdout.read(min(4096, 65537 - len(output))):
                        output.extend(chunk)
                        if len(output) > 65536:
                            raise ValueError("Media metadata allocation limit")
                    return bytes(output)

                output = await asyncio.wait_for(read_metadata(), 20)
                if len(output) > 65536 or await asyncio.wait_for(process.wait(), 20) != 0:
                    raise ValueError("Invalid media metadata")
                data: dict[str, Any] = json.loads(output)
                duration = float(data.get("format", {}).get("duration", 0))
                if not 0 <= duration < 365 * 86400:
                    raise ValueError("Invalid media duration")
                codecs = {
                    s.get("codec_name")
                    for s in data.get("streams", [])
                    if s.get("codec_type") in {"audio", "video"}
                }
                native = (
                    PurePath(filename).suffix.lower()
                    in {
                        ".mp4",
                        ".mov",
                        ".m4v",
                        ".3gp",
                        ".3g2",
                        ".mkv",
                        ".webm",
                        ".mp3",
                        ".wav",
                        ".m4a",
                        ".m4b",
                        ".aac",
                        ".ogg",
                        ".oga",
                        ".opus",
                        ".flac",
                        ".amr",
                    }
                    and bool(codecs)
                    and codecs
                    <= {
                        "h264",
                        "aac",
                        "mp3",
                        "vp8",
                        "vp9",
                        "opus",
                        "vorbis",
                        "flac",
                        "pcm_s16le",
                        "amr_nb",
                        "amr_wb",
                    }
                )
                result = MediaInfo(round(duration * 1000), native)
                self._cache[key] = result
                while len(self._cache) > 128:
                    self._cache.popitem(last=False)
                return result
            except (ValueError, KeyError, TimeoutError) as exc:
                raise ApiError(422, "playback_format", "This media could not be decoded") from exc
            finally:
                if process.returncode is None:
                    process.kill()
                await process.wait()

    async def open(self, key: str, start: float, quality: int = 720) -> TranscodedStream:
        try:
            await asyncio.wait_for(self._slots.acquire(), 0.1)
        except TimeoutError as exc:
            raise ApiError(503, "playback_busy", "Compatible playback capacity is busy") from exc
        process = None
        try:
            url = await self._url(key)
            # Use a single A/V decoder and muxer, not separate transcoding jobs.
            options = self._input(url)
            options[0:0] = ["-ss", str(start)]
            process = await asyncio.create_subprocess_exec(
                "ffmpeg",
                "-nostdin",
                *options,
                "-map",
                "0:v:0?",
                "-map",
                "0:a:0?",
                "-sn",
                "-dn",
                "-vf",
                f"scale=-2:'trunc(min({quality},ih)/2)*2'",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-threads",
                "2",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                "-g",
                "48",
                "-movflags",
                "+empty_moov+frag_keyframe+default_base_moof",
                "-frag_duration",
                "2000000",
                "-f",
                "mp4",
                "pipe:1",
                stdout=asyncio.subprocess.PIPE,
                stderr=asyncio.subprocess.DEVNULL,
            )
            assert process.stdout is not None
            first = await asyncio.wait_for(process.stdout.read(256 * 1024), 30)
            if not first:
                raise ValueError("No compatible media output")
            return TranscodedStream(process, first, self._slots)
        except BaseException as exc:
            if process is not None:
                if process.returncode is None:
                    process.kill()
                await process.wait()
            self._slots.release()
            if isinstance(exc, (OSError, TimeoutError, ValueError)):
                raise ApiError(422, "playback_format", "This media could not be decoded") from exc
            raise
