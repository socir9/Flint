from __future__ import annotations

import asyncio
import base64
import io
import struct
import wave
from collections.abc import Callable

import pytest
from PIL import Image

from orbitchat.config import Settings
from orbitchat.db.models import UploadPurpose
from orbitchat.uploads.scanner import (
    ClamAVScanner,
    DevelopmentAllowScanner,
    ScanLimitExceeded,
    ScanStatus,
    create_scanner,
)
from orbitchat.uploads.validation import (
    UploadValidationError,
    _image_dimensions,
    _jpeg_dimensions,
    _ogg_opus_metadata,
    _read_ebml_size,
    _webm_element_payload,
    _webm_opus_metadata,
    inspect_upload,
    sanitize_filename,
    validate_claim,
)

PNG_1X1 = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
)


def _wav(duration_ms: int = 100) -> bytes:
    output = io.BytesIO()
    with wave.open(output, "wb") as audio:
        audio.setnchannels(1)
        audio.setsampwidth(2)
        audio.setframerate(8_000)
        audio.writeframes(b"\x00\x00" * (8_000 * duration_ms // 1000))
    return output.getvalue()


def _ogg_page(payload: bytes, *, granule: int, sequence: int) -> bytes:
    return (
        b"OggS"
        + bytes([0, 0])
        + granule.to_bytes(8, "little")
        + (1).to_bytes(4, "little")
        + sequence.to_bytes(4, "little")
        + b"\x00\x00\x00\x00"
        + b"\x01"
        + bytes([len(payload)])
        + payload
    )


def _ogg_opus() -> bytes:
    pre_skip = 312
    opus_head = (
        b"OpusHead"
        + b"\x01\x01"
        + pre_skip.to_bytes(2, "little")
        + (48_000).to_bytes(4, "little")
        + b"\x00\x00\x00"
    )
    return _ogg_page(opus_head, granule=0, sequence=0) + _ogg_page(
        b"\xf8\xff\xfe", granule=48_000 + pre_skip, sequence=1
    )


def _webm_opus() -> bytes:
    ebml_payload = b"\x42\x82\x84webm"
    return (
        b"\x1a\x45\xdf\xa3"
        + bytes([0x80 | len(ebml_payload)])
        + ebml_payload
        + b"A_OPUS"
        + b"\x2a\xd7\xb1\x83\x0f\x42\x40"
        + b"\x44\x89\x84"
        + struct.pack(">f", 1_000.0)
    )


def _jpeg(width: int = 2, height: int = 1) -> bytes:
    frame_payload = (
        b"\x08"
        + height.to_bytes(2, "big")
        + width.to_bytes(2, "big")
        + b"\x03\x01\x11\x00\x02\x11\x00\x03\x11\x00"
    )
    return b"\xff\xd8\xff\xc0" + (17).to_bytes(2, "big") + frame_payload


def _webm_element(identifier: bytes, payload: bytes) -> bytes:
    assert len(payload) < 127
    return identifier + bytes([0x80 | len(payload)]) + payload


def test_filename_claim_and_content_validation() -> None:
    assert sanitize_filename("../../CON?.png") == "_.._CON_.png"
    assert sanitize_filename("CON.txt") == "_CON.txt"
    assert sanitize_filename("\x00  ") == "upload.bin"
    assert validate_claim("photo.PNG", "IMAGE/PNG; charset=binary", UploadPurpose.ATTACHMENT) == (
        "photo.PNG",
        "image/png",
    )
    with pytest.raises(UploadValidationError, match="not allowed"):
        validate_claim("payload.exe", "application/x-msdownload", UploadPurpose.AVATAR)
    with pytest.raises(UploadValidationError, match="extension"):
        validate_claim("payload.exe", "image/png", UploadPurpose.AVATAR)
    with pytest.raises(UploadValidationError, match="Voice messages"):
        validate_claim("voice.mp3", "audio/mpeg", UploadPurpose.VOICE_MESSAGE)

    image = inspect_upload(PNG_1X1, "image/png", UploadPurpose.ATTACHMENT)
    assert (image.image_width, image.image_height) == (1, 1)
    assert inspect_upload(b"hello orbit", "text/plain", UploadPurpose.ATTACHMENT).content_type == (
        "text/plain"
    )
    with pytest.raises(UploadValidationError, match="do not match"):
        inspect_upload(PNG_1X1, "application/pdf", UploadPurpose.ATTACHMENT)
    with pytest.raises(UploadValidationError, match="do not match"):
        inspect_upload(b"hello\x00orbit", "text/plain", UploadPurpose.ATTACHMENT)
    with pytest.raises(UploadValidationError, match="do not match"):
        inspect_upload(b"\xff", "text/plain", UploadPurpose.ATTACHMENT)
    with pytest.raises(UploadValidationError, match="do not match"):
        inspect_upload(b"unrecognized bytes", "application/pdf", UploadPurpose.ATTACHMENT)
    with pytest.raises(UploadValidationError, match="could not be read"):
        inspect_upload(b"\x89PNG\r\n\x1a\n", "image/png", UploadPurpose.ATTACHMENT)
    for width, height in ((0, 1), (1, 0), (20_000, 1), (1, 20_000), (10_001, 10_001)):
        invalid_dimensions = bytearray(PNG_1X1)
        invalid_dimensions[16:24] = width.to_bytes(4, "big") + height.to_bytes(4, "big")
        with pytest.raises(UploadValidationError, match="dimensions are invalid"):
            inspect_upload(bytes(invalid_dimensions), "image/png", UploadPurpose.ATTACHMENT)

    gif = inspect_upload(b"GIF89a\x02\x00\x03\x00", "image/gif", UploadPurpose.ATTACHMENT)
    assert (gif.image_width, gif.image_height) == (2, 3)
    jpeg = inspect_upload(_jpeg(), "image/jpeg", UploadPurpose.ATTACHMENT)
    assert (jpeg.image_width, jpeg.image_height) == (2, 1)


@pytest.mark.parametrize(("image_format", "mime"), [("PNG", "image/png"), ("JPEG", "image/jpeg")])
def test_avatar_decoder_accepts_regular_images_and_rejects_truncation(
    image_format: str, mime: str
) -> None:
    with Image.new("RGB", (8, 5), (21, 67, 93)) as image, io.BytesIO() as output:
        options = {}
        if image_format == "JPEG":
            exif = Image.Exif()
            exif[274] = 1  # Normal orientation.
            options["exif"] = exif
        image.save(output, format=image_format, **options)
        payload = output.getvalue()

    avatar = inspect_upload(payload, mime, UploadPurpose.AVATAR)
    assert (avatar.image_width, avatar.image_height) == (8, 5)
    with pytest.raises(UploadValidationError):
        inspect_upload(payload[: len(payload) // 2], mime, UploadPurpose.AVATAR)


def test_avatar_decoder_enforces_dimension_limit() -> None:
    with Image.new("RGB", (4097, 1)) as image, io.BytesIO() as output:
        image.save(output, format="PNG")
        with pytest.raises(UploadValidationError, match="4096 by 4096"):
            inspect_upload(output.getvalue(), "image/png", UploadPurpose.AVATAR)


def test_jpeg_and_audio_parser_reject_malformed_metadata() -> None:
    assert _jpeg_dimensions(b"\xff\xd8\x00" + _jpeg()[2:]) == (2, 1)
    for malformed in (
        b"not-jpeg",
        b"\xff\xd8\xff",
        b"\xff\xd8\xff\xd9",
        b"\xff\xd8\xff\xe0\x00\x01",
        b"\xff\xd8\xff\xe0\x00\x10short",
    ):
        with pytest.raises(UploadValidationError, match="JPEG"):
            _jpeg_dimensions(malformed)
    for malformed in (
        b"\xff\xd8" + b"\xff" * 4,
        b"\xff\xd8\xff\xd8\xff\xe0\x00\x01",
        b"\xff\xd8\xff\xe0\x00\x02",
        b"\xff\xd8\x00\xff\xff\xe0\x00",
    ):
        with pytest.raises(UploadValidationError, match="JPEG"):
            _jpeg_dimensions(malformed)
    with pytest.raises(UploadValidationError, match="dimensions could not be read"):
        _image_dimensions(b"unsupported", "image/webp")

    empty_wav = _wav(0)
    with pytest.raises(UploadValidationError, match="duration is invalid"):
        inspect_upload(empty_wav, "audio/wav", UploadPurpose.VOICE_MESSAGE)
    with pytest.raises(UploadValidationError, match="unsupported"):
        inspect_upload(
            b"ID3\x04\x00\x00\x00\x00\x00\x00",
            "audio/mpeg",
            UploadPurpose.VOICE_MESSAGE,
        )


def test_verified_voice_metadata_for_supported_recording_formats() -> None:
    wav = inspect_upload(_wav(100), "audio/wav", UploadPurpose.VOICE_MESSAGE)
    assert wav.audio_duration_ms == 100
    assert wav.audio_codec == "pcm_s16le"

    ogg = inspect_upload(_ogg_opus(), "audio/ogg", UploadPurpose.VOICE_MESSAGE)
    assert ogg.audio_duration_ms == 1000
    assert ogg.audio_codec == "opus"

    webm = inspect_upload(_webm_opus(), "audio/webm", UploadPurpose.VOICE_MESSAGE)
    assert webm.audio_duration_ms == 1000
    assert webm.audio_codec == "opus"

    with pytest.raises(UploadValidationError, match="metadata"):
        inspect_upload(b"RIFF\x00\x00\x00\x00WAVE", "audio/wav", UploadPurpose.VOICE_MESSAGE)


def test_ogg_and_webm_parser_boundaries() -> None:
    with pytest.raises(ValueError, match="Opus header"):
        _ogg_opus_metadata(b"OggS" + b"\x00" * 30)
    with pytest.raises(ValueError, match="page header"):
        _ogg_opus_metadata(b"X" * 27 + b"OpusHead\x01\x01\x00\x00")

    opus = bytearray(b"OggS" + b"\x00" * 28)
    opus[8:20] = b"OpusHead\x01\x01\x00\x00"
    opus[26] = 10
    with pytest.raises(ValueError, match="segment table"):
        _ogg_opus_metadata(bytes(opus))
    opus = bytearray(_ogg_opus())
    opus[27] = 255
    with pytest.raises(ValueError, match="page is truncated"):
        _ogg_opus_metadata(bytes(opus[:60]))
    with pytest.raises(ValueError, match="duration is unavailable"):
        _ogg_opus_metadata(_ogg_opus() + b"tail")
    sentinel_then_audio = _ogg_page(b"OpusHead\x01\x01\x00\x00", granule=0, sequence=0)
    sentinel_then_audio += _ogg_page(b"x", granule=(1 << 64) - 1, sequence=1)
    sentinel_then_audio += _ogg_page(b"x", granule=48_000, sequence=2)
    assert _ogg_opus_metadata(sentinel_then_audio) == (1000, "opus")

    with pytest.raises(ValueError, match="size is invalid"):
        _read_ebml_size(b"\x00", 0)
    with pytest.raises(ValueError, match="size is invalid"):
        _read_ebml_size(b"\x81", 1)
    with pytest.raises(ValueError, match="size is truncated"):
        _read_ebml_size(b"\x40", 0)
    assert _read_ebml_size(b"\x40\x01", 0) == (1, 2)
    with pytest.raises(ValueError, match="element is missing"):
        _webm_element_payload(b"webm", b"\x44\x89")
    with pytest.raises(ValueError, match="element is truncated"):
        _webm_element_payload(b"\x44\x89\x85x", b"\x44\x89")

    base = b"webm A_OPUS "
    duration = b"\x44\x89"
    double_duration = _webm_element(duration, struct.pack(">d", 1_000.0))
    assert _webm_opus_metadata(base + double_duration) == (1000, "opus")
    oversized_scale = _webm_element(b"\x2a\xd7\xb1", b"123456789")
    assert _webm_opus_metadata(base + oversized_scale + double_duration) == (1000, "opus")
    for payload in (b"\x00\x01", struct.pack(">f", float("nan")), struct.pack(">f", 0.0)):
        with pytest.raises(ValueError, match="duration is invalid"):
            _webm_opus_metadata(base + _webm_element(duration, payload))
    with pytest.raises(ValueError, match="track is missing"):
        _webm_opus_metadata(b"webm without codec")


async def _scanner_server(
    reply_factory: Callable[[bytes], bytes],
) -> tuple[asyncio.AbstractServer, int]:
    async def handle(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        command = await reader.readuntil(b"\0")
        data = b""
        if command == b"zINSTREAM\0":
            while True:
                size = struct.unpack(">I", await reader.readexactly(4))[0]
                if size == 0:
                    break
                data += await reader.readexactly(size)
        writer.write(reply_factory(command + data))
        await writer.drain()
        writer.close()
        await writer.wait_closed()

    server = await asyncio.start_server(handle, "127.0.0.1", 0)
    port = int(server.sockets[0].getsockname()[1])
    return server, port


async def test_clamav_protocol_and_development_scanner() -> None:
    development = DevelopmentAllowScanner()
    await development.ping()
    assert (await development.scan(b"anything")).status is ScanStatus.CLEAN

    def replies(request: bytes) -> bytes:
        if request.startswith(b"zVERSIONCOMMANDS"):
            return b"ClamAV 1.x INSTREAM\0"
        if request.endswith(b"infected"):
            return b"stream: Eicar-Test-Signature FOUND\0"
        return b"stream: OK\0"

    server, port = await _scanner_server(replies)
    async with server:
        scanner = ClamAVScanner("127.0.0.1", port, 1, limits_verified=True)
        await scanner.ping()
        assert (await scanner.scan(b"clean")).status is ScanStatus.CLEAN
        infected = await scanner.scan(b"infected")
        assert infected.status is ScanStatus.INFECTED
        assert "Eicar-Test-Signature" in infected.detail

    unknown, unknown_port = await _scanner_server(lambda request: b"stream: ERROR\0")
    async with unknown:
        with pytest.raises(ConnectionError, match="indeterminate"):
            await ClamAVScanner("127.0.0.1", unknown_port, 1, limits_verified=True).scan(b"sample")

    unsupported, unsupported_port = await _scanner_server(lambda request: b"ClamAV 1.x\0")
    async with unsupported:
        with pytest.raises(ConnectionError, match="INSTREAM"):
            await ClamAVScanner("127.0.0.1", unsupported_port, 1, limits_verified=True).ping()


async def test_clamav_transport_failures_and_scanner_factory() -> None:
    async def disconnect(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        await reader.read(64)
        writer.close()
        await writer.wait_closed()

    server = await asyncio.start_server(disconnect, "127.0.0.1", 0)
    port = int(server.sockets[0].getsockname()[1])
    async with server:
        scanner = ClamAVScanner("127.0.0.1", port, 1, limits_verified=True)
        with pytest.raises(ConnectionError, match="compatibility"):
            await scanner.ping()
        with pytest.raises(ConnectionError, match="scan failed"):
            await scanner.scan(b"sample")

    assert isinstance(
        create_scanner(Settings(environment="test", malware_scanner_mode="development_allow")),
        DevelopmentAllowScanner,
    )
    assert isinstance(
        create_scanner(Settings(environment="test", malware_scanner_mode="clamav")),
        ClamAVScanner,
    )


@pytest.mark.parametrize(
    "reply",
    [
        b"INSTREAM size limit exceeded. ERROR\0",
        b"stream: Heuristics.Limits.Exceeded.MaxFileSize FOUND\0",
        b"stream: Heuristics.Limits.Exceeded.MaxScanSize FOUND\0",
    ],
)
async def test_known_scanner_size_limits_are_distinct_from_clean_and_malware(reply: bytes) -> None:
    server, port = await _scanner_server(lambda _: reply)
    async with server:
        with pytest.raises(ScanLimitExceeded):
            await ClamAVScanner("127.0.0.1", port, 1, limits_verified=True).scan(
                io.BytesIO(b"payload")
            )


@pytest.mark.parametrize(
    "reply",
    [
        b"stream: Heuristics.Limits.Exceeded.MaxRecursion FOUND\0",
        b"stream: Heuristics.Limits.Exceeded.MaxFiles FOUND\0",
        b"stream: Heuristics.Limits.Exceeded.MaxScanTime FOUND\0",
        b"stream: Heuristics.Limits.Exceeded FOUND\0",
    ],
)
async def test_non_size_scanner_limits_cannot_bypass_inspection(reply: bytes) -> None:
    server, port = await _scanner_server(lambda _: reply)
    async with server:
        with pytest.raises(ConnectionError) as error:
            await ClamAVScanner("127.0.0.1", port, 1, limits_verified=True).scan(
                io.BytesIO(b"payload")
            )
        assert not isinstance(error.value, ScanLimitExceeded)
