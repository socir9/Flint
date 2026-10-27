from __future__ import annotations

import asyncio
import contextlib
import shutil
import subprocess
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

import pytest

from orbitchat.uploads.playback import PlaybackReader
from orbitchat.uploads.transcode import PlaybackTranscoder
from tests.unit.test_playback import Storage

pytestmark = pytest.mark.skipif(shutil.which("ffmpeg") is None, reason="FFmpeg is required")


def generated(tmp_path: Path, extension: str, codec: str, audio: bool = False) -> bytes:
    target = tmp_path / ("owned." + extension)
    command = [
        "ffmpeg",
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:sample_rate=48000" if audio else "testsrc2=size=64x48:rate=25",
        "-t",
        "0.8",
        "-c:a" if audio else "-c:v",
        codec,
    ]
    if not audio:
        command.extend(["-an", "-b:v", "64k"])
    subprocess.run([*command, str(target)], check=True, capture_output=True, timeout=20)
    return target.read_bytes()


@pytest.mark.parametrize(
    "extension,codec,audio",
    [
        ("mp4", "mpeg4", False),
        ("mov", "mpeg4", False),
        ("m4v", "mpeg4", False),
        ("3gp", "mpeg4", False),
        ("3g2", "mpeg4", False),
        ("m4a", "aac", True),
        ("m4b", "aac", True),
    ],
)
async def test_real_faststart_family_decodes_from_nonseekable_ram_pipe(
    tmp_path: Path,
    extension: str,
    codec: str,
    audio: bool,
) -> None:
    original = await asyncio.to_thread(generated, tmp_path, extension, codec, audio)
    storage = Storage(original)
    reader = PlaybackReader(storage)  # type: ignore[arg-type]
    plan = await reader.plan("original", "sha", len(original))
    # .m4v is ambiguous: FFmpeg normally writes raw MPEG4 there; explicitly use
    # its MP4 container in that case below rather than assuming the suffix.
    if extension == "m4v" and plan.mode != "faststart":
        target = tmp_path / "container.m4v"
        await asyncio.to_thread(
            subprocess.run,
            [
                "ffmpeg",
                "-v",
                "error",
                "-i",
                str(tmp_path / "owned.m4v"),
                "-c",
                "copy",
                "-f",
                "mp4",
                str(target),
            ],
            check=True,
            capture_output=True,
        )
        original = target.read_bytes()
        storage = Storage(original)
        reader = PlaybackReader(storage)  # type: ignore[arg-type]
        plan = await reader.plan("original", "sha", len(original))
    assert plan.mode == "faststart"
    moved = await reader.block("original", plan, 0, len(original))
    decoded = await asyncio.to_thread(
        subprocess.run,
        ["ffmpeg", "-v", "error", "-i", "pipe:0", "-f", "null", "-"],
        input=moved,
        capture_output=True,
        timeout=10,
    )
    assert decoded.returncode == 0, decoded.stderr.decode()
    assert storage.data == original


@pytest.mark.parametrize(
    "extension,codec",
    [
        ("avi", "mpeg4"),
        ("flv", "flv"),
        ("wmv", "msmpeg4v3"),
        ("mkv", "mpeg4"),
        ("webm", "libvpx"),
        ("mpg", "mpeg2video"),
        ("ts", "mpeg2video"),
        ("ogv", "libtheora"),
        ("m4v", "mpeg4"),
        ("m2v", "mpeg2video"),
    ],
)
async def test_other_containers_offer_decodable_fragmented_mp4_without_media_spool(
    tmp_path: Path,
    extension: str,
    codec: str,
) -> None:
    data = await asyncio.to_thread(generated, tmp_path, extension, codec)

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_args: Any) -> None:
            pass

        def do_GET(self) -> None:
            offset = int(self.headers.get("Range", "bytes=0-")[6:].split("-")[0] or 0)
            self.send_response(206 if "Range" in self.headers else 200)
            self.send_header("Content-Length", str(len(data) - offset))
            self.send_header("Accept-Ranges", "bytes")
            if "Range" in self.headers:
                self.send_header("Content-Range", f"bytes {offset}-{len(data) - 1}/{len(data)}")
            self.end_headers()
            with contextlib.suppress(BrokenPipeError, ConnectionResetError):
                self.wfile.write(data[offset:])

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()

    class RemoteStorage:
        async def playback_url(self, _key: str) -> str:
            return f"http://127.0.0.1:{server.server_port}/owned"

    before = await asyncio.to_thread(lambda: set(tmp_path.iterdir()))
    transcoder = PlaybackTranscoder(RemoteStorage())  # type: ignore[arg-type]
    try:
        info = await transcoder.info("original", "owned." + extension)
        assert 0 <= info.duration_ms <= 1500
        if extension in {"avi", "flv", "wmv", "mpg", "ts", "ogv"}:
            assert not info.compatible
        stream = await transcoder.open("original", 0.2)
        output = b"".join([chunk async for chunk in stream.chunks()])
        assert output[4:8] == b"ftyp"
        assert output.index(b"moov") < output.index(b"mdat")
        decoded = await asyncio.to_thread(
            subprocess.run,
            ["ffmpeg", "-v", "error", "-i", "pipe:0", "-f", "null", "-"],
            input=output,
            capture_output=True,
            timeout=10,
        )
        assert decoded.returncode == 0, decoded.stderr.decode()
        assert stream.process.returncode == 0
        assert await asyncio.to_thread(lambda: set(tmp_path.iterdir())) == before
        # Closing a consumer midway releases its subprocess and concurrency slot.
        cancelled = await transcoder.open("original", 0)
        await cancelled.close()
        assert cancelled.process.returncode is not None
        await cancelled.close()  # idempotent cleanup
    finally:
        await asyncio.to_thread(server.shutdown)
        server.server_close()
        worker.join(timeout=2)
