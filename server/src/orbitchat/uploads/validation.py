from __future__ import annotations

import codecs
import io
import math
import struct
import unicodedata
import warnings
import wave
from dataclasses import dataclass
from pathlib import PurePath
from typing import BinaryIO, cast, overload

import filetype
from PIL import Image, UnidentifiedImageError

from orbitchat.db.models import UploadPurpose

MIME_EXTENSIONS: dict[str, frozenset[str]] = {
    "application/pdf": frozenset({".pdf"}),
    "audio/mpeg": frozenset({".mp3"}),
    "audio/ogg": frozenset({".ogg", ".opus"}),
    "audio/wav": frozenset({".wav", ".wave"}),
    "audio/webm": frozenset({".webm"}),
    "image/gif": frozenset({".gif"}),
    "image/jpeg": frozenset({".jpg", ".jpeg", ".jpe"}),
    "image/png": frozenset({".png"}),
    "text/plain": frozenset({".txt", ".log", ".md"}),
    "video/mp4": frozenset({".mp4", ".m4v"}),
    "video/webm": frozenset({".webm"}),
}
VOICE_MIME_TYPES = frozenset({"audio/ogg", "audio/wav", "audio/webm"})
WINDOWS_RESERVED_NAMES = frozenset(
    {
        "CON",
        "PRN",
        "AUX",
        "NUL",
        *(f"COM{index}" for index in range(1, 10)),
        *(f"LPT{index}" for index in range(1, 10)),
    }
)
MAX_IMAGE_DIMENSION = 16_384
MAX_IMAGE_PIXELS = 100_000_000
READ_CHUNK = 64 * 1024


class FileBytes:
    """Small random-access reads over a private spool, without mapping/copying its body."""

    def __init__(self, source: BinaryIO) -> None:
        self.source = source
        source.seek(0, io.SEEK_END)
        self.size = source.tell()
        self.window_start = 0
        self.window = b""

    def __len__(self) -> int:
        return self.size

    @overload
    def __getitem__(self, key: int) -> int: ...

    @overload
    def __getitem__(self, key: slice) -> bytes: ...

    def __getitem__(self, key: int | slice) -> int | bytes:
        if isinstance(key, int):
            position = key if key >= 0 else self.size + key
            if not 0 <= position < self.size:
                raise IndexError(position)
            if not self.window_start <= position < self.window_start + len(self.window):
                self.source.seek(position)
                self.window_start = position
                self.window = self.source.read(READ_CHUNK)
            return self.window[position - self.window_start]
        start, stop, step = key.indices(self.size)
        if step != 1 or stop - start > READ_CHUNK:
            raise ValueError("metadata read exceeds the bounded parser window")
        self.source.seek(start)
        return self.source.read(max(0, stop - start))

    def startswith(self, prefix: bytes) -> bool:
        return self[: len(prefix)] == prefix

    def find(self, needle: bytes, start: int = 0) -> int:
        offset = start
        carry = b""
        while offset < self.size:
            chunk = self[offset : min(self.size, offset + READ_CHUNK)]
            if not chunk:
                raise OSError("private upload spool was truncated")
            window = carry + chunk
            found = window.find(needle)
            if found >= 0:
                return offset - len(carry) + found
            carry = window[-(len(needle) - 1) :] if len(needle) > 1 else b""
            offset += len(chunk)
        return -1


UploadBytes = bytes | FileBytes


def _source(data: UploadBytes) -> BinaryIO:
    if isinstance(data, bytes):
        return io.BytesIO(data)
    data.source.seek(0)
    return data.source


class AvatarDecodeReader(io.BufferedIOBase):
    """Borrow the spool without exposing unbounded reads or native mmap access.

    Decoder work is bounded independently of upload policy: each verify/load pass
    may read at most eight encoded bytes per pixel plus 2 MiB of container overhead.
    The pixel policy already limits avatars to 4096 squared. Seek never replenishes
    this budget, so repeated metadata/animation structures cannot evade it.
    """

    def __init__(self, source: BinaryIO, width: int, height: int) -> None:
        self.source = source
        self.remaining = width * height * 8 + 2 * 1024 * 1024

    def read(self, size: int | None = -1) -> bytes:
        if size is None or size < 0 or size > min(self.remaining, 1024 * 1024):
            raise ValueError("avatar decoder read budget exceeded")
        data = self.source.read(size)
        self.remaining -= len(data)
        return data

    def seek(self, offset: int, whence: int = io.SEEK_SET) -> int:
        return self.source.seek(offset, whence)

    def tell(self) -> int:
        return self.source.tell()


def inspect_upload_file(
    source: BinaryIO, claimed_content_type: str, purpose: UploadPurpose
) -> UploadInspection:
    try:
        return inspect_upload(FileBytes(source), claimed_content_type, purpose)
    except UploadValidationError:
        if purpose is not UploadPurpose.ATTACHMENT:
            raise
        # Invalid media is still a file. Keep its original bytes as download-only,
        # without exposing unverified dimensions, audio metadata or an inline MIME.
        return UploadInspection(content_type="application/octet-stream")


class UploadValidationError(ValueError):
    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code
        self.message = message


@dataclass(frozen=True, slots=True)
class UploadInspection:
    content_type: str
    image_width: int | None = None
    image_height: int | None = None
    audio_duration_ms: int | None = None
    audio_codec: str | None = None


def normalize_content_type(value: str) -> str:
    return value.partition(";")[0].strip().casefold()


def sanitize_filename(value: str) -> str:
    normalized = unicodedata.normalize("NFKC", value)
    cleaned = "".join(
        "_" if character in '<>:"/\\|?*' or unicodedata.category(character) == "Cc" else character
        for character in normalized
    )
    cleaned = " ".join(cleaned.split()).strip(" .")
    if not cleaned or not cleaned.strip("_.-"):
        cleaned = "upload.bin"
    path = PurePath(cleaned)
    stem = path.stem or "upload"
    suffix = path.suffix
    if stem.upper() in WINDOWS_RESERVED_NAMES:
        stem = f"_{stem}"
    maximum_stem = max(1, 180 - len(suffix))
    return f"{stem[:maximum_stem]}{suffix}"[:180]


def validate_claim(
    filename: str,
    content_type: str,
    purpose: UploadPurpose,
) -> tuple[str, str]:
    safe_filename = sanitize_filename(filename)
    normalized_type = normalize_content_type(content_type)
    suffix = PurePath(safe_filename).suffix.casefold()
    if purpose is UploadPurpose.ATTACHMENT and (
        normalized_type not in MIME_EXTENSIONS
        or (suffix and suffix not in MIME_EXTENSIONS[normalized_type])
    ):
        return safe_filename, "application/octet-stream"
    if normalized_type not in MIME_EXTENSIONS:
        raise UploadValidationError("mime_not_allowed", "This file type is not allowed")
    if purpose is UploadPurpose.VOICE_MESSAGE and normalized_type not in VOICE_MIME_TYPES:
        raise UploadValidationError(
            "voice_mime_not_allowed", "Voice messages must use WAV, Ogg Opus, or WebM Opus"
        )
    if purpose is UploadPurpose.AVATAR and normalized_type not in {"image/png", "image/jpeg"}:
        raise UploadValidationError("avatar_mime_not_allowed", "Avatars must be PNG or JPEG")
    if suffix and suffix not in MIME_EXTENSIONS[normalized_type]:
        raise UploadValidationError(
            "extension_mismatch", "Filename extension does not match the claimed file type"
        )
    return safe_filename, normalized_type


def inspect_upload(
    data: UploadBytes, claimed_content_type: str, purpose: UploadPurpose
) -> UploadInspection:
    if claimed_content_type == "application/octet-stream":
        if purpose is not UploadPurpose.ATTACHMENT:
            raise UploadValidationError(
                "mime_not_allowed", "Opaque files are only supported as attachments"
            )
        # Opaque downloads keep their original bytes and never become inline media.
        # Completion still verifies size/hash and applies the configured scan policy.
        return UploadInspection(content_type="application/octet-stream")
    detected = _detect_content_type(data, claimed_content_type)
    if detected != claimed_content_type:
        raise UploadValidationError(
            "content_type_mismatch", "Uploaded bytes do not match the claimed file type"
        )
    width: int | None = None
    height: int | None = None
    if detected.startswith("image/"):
        width, height = _image_dimensions(data, detected)
        if (
            width <= 0
            or height <= 0
            or width > MAX_IMAGE_DIMENSION
            or height > MAX_IMAGE_DIMENSION
            or width * height > MAX_IMAGE_PIXELS
        ):
            raise UploadValidationError("image_dimensions_invalid", "Image dimensions are invalid")
    if purpose is UploadPurpose.AVATAR:
        if detected not in {"image/png", "image/jpeg"}:
            raise UploadValidationError("avatar_invalid", "Avatars must be PNG or JPEG")
        if width is None or height is None or max(width, height) > 4096:
            raise UploadValidationError(
                "avatar_dimensions_invalid", "Avatars must be at most 4096 by 4096 pixels"
            )
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("error", Image.DecompressionBombWarning)
                for verify in (True, False):
                    with (
                        AvatarDecodeReader(_source(data), width, height) as source,
                        Image.open(cast(BinaryIO, source), formats=("PNG", "JPEG")) as image,
                    ):
                        if image.size != (width, height):
                            raise ValueError("avatar dimensions changed during decoding")
                        if verify:
                            image.verify()
                        else:
                            image.load()
        except (
            OSError,
            ValueError,
            UnidentifiedImageError,
            Image.DecompressionBombError,
            Image.DecompressionBombWarning,
        ) as exc:
            raise UploadValidationError("avatar_invalid", "The avatar image is malformed") from exc
    duration: int | None = None
    codec: str | None = None
    if purpose is UploadPurpose.VOICE_MESSAGE:
        duration, codec = _audio_metadata(data, detected)
        if duration <= 0:
            raise UploadValidationError("audio_metadata_invalid", "Audio duration is invalid")
    return UploadInspection(
        content_type=detected,
        image_width=width,
        image_height=height,
        audio_duration_ms=duration,
        audio_codec=codec,
    )


def _detect_content_type(data: UploadBytes, claimed_content_type: str) -> str:
    if claimed_content_type == "text/plain":
        decoder = codecs.getincrementaldecoder("utf-8")()
        try:
            for position in range(0, len(data), READ_CHUNK):
                chunk = data[position : position + READ_CHUNK]
                if b"\x00" in chunk:
                    return "application/octet-stream"
                decoder.decode(chunk)
            decoder.decode(b"", final=True)
        except UnicodeDecodeError:
            return "application/octet-stream"
        return "text/plain"
    kind = filetype.guess(data[:261])
    if kind is None:
        return "application/octet-stream"
    detected = normalize_content_type(cast(str, kind.mime))
    aliases = {
        "audio/x-wav": "audio/wav",
        "image/jpg": "image/jpeg",
    }
    detected = aliases.get(detected, detected)
    if (
        claimed_content_type == "audio/webm"
        and detected == "video/webm"
        and data.find(b"A_OPUS") >= 0
    ):
        return "audio/webm"
    return detected


def _image_dimensions(data: UploadBytes, content_type: str) -> tuple[int, int]:
    try:
        if content_type == "image/png" and data.startswith(b"\x89PNG\r\n\x1a\n"):
            return struct.unpack(">II", data[16:24])
        if content_type == "image/gif" and data[:6] in {b"GIF87a", b"GIF89a"}:
            return struct.unpack("<HH", data[6:10])
        if content_type == "image/jpeg":
            return _jpeg_dimensions(data)
    except (IndexError, struct.error):
        pass
    raise UploadValidationError("image_metadata_invalid", "Image dimensions could not be read")


def _jpeg_dimensions(data: UploadBytes) -> tuple[int, int]:
    if not data.startswith(b"\xff\xd8"):
        raise UploadValidationError("image_metadata_invalid", "JPEG header is invalid")
    position = 2
    start_of_frame = {0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF}
    while position + 4 <= len(data):
        if data[position] != 0xFF:
            position = data.find(b"\xff", position)
            if position < 0:
                break
        while position < len(data) and data[position] == 0xFF:
            position += 1
        if position >= len(data):
            break
        marker = data[position]
        position += 1
        if marker in {0xD8, 0xD9}:
            continue
        if position + 2 > len(data):
            break
        segment_length = int.from_bytes(data[position : position + 2], "big")
        if segment_length < 2 or position + segment_length > len(data):
            break
        if marker in start_of_frame and segment_length >= 7:
            height = int.from_bytes(data[position + 3 : position + 5], "big")
            width = int.from_bytes(data[position + 5 : position + 7], "big")
            return width, height
        position += segment_length
    raise UploadValidationError("image_metadata_invalid", "JPEG dimensions could not be read")


def _audio_metadata(data: UploadBytes, content_type: str) -> tuple[int, str]:
    try:
        if content_type == "audio/wav":
            with wave.open(_source(data), "rb") as audio:
                frame_rate = audio.getframerate()
                frame_count = audio.getnframes()
                sample_bits = audio.getsampwidth() * 8
            return math.ceil(frame_count * 1000 / frame_rate), f"pcm_s{sample_bits}le"
        if content_type == "audio/ogg":
            return _ogg_opus_metadata(data)
        if content_type == "audio/webm":
            return _webm_opus_metadata(data)
    except (EOFError, ValueError, wave.Error, ZeroDivisionError, struct.error) as exc:
        raise UploadValidationError(
            "audio_metadata_invalid", "Audio metadata could not be verified"
        ) from exc
    raise UploadValidationError("audio_metadata_invalid", "Audio format is unsupported")


def _ogg_opus_metadata(data: UploadBytes) -> tuple[int, str]:
    opus_offset = data.find(b"OpusHead")
    if opus_offset < 0 or opus_offset + 12 > len(data):
        raise ValueError("Opus header is missing")
    pre_skip = int.from_bytes(data[opus_offset + 10 : opus_offset + 12], "little")
    position = 0
    last_granule = -1
    while position + 27 <= len(data):
        if data[position : position + 4] != b"OggS":
            raise ValueError("Ogg page header is invalid")
        segment_count = data[position + 26]
        header_end = position + 27 + segment_count
        if header_end > len(data):
            raise ValueError("Ogg segment table is truncated")
        payload_size = sum(data[position + 27 : header_end])
        page_end = header_end + payload_size
        if page_end > len(data):
            raise ValueError("Ogg page is truncated")
        granule = int.from_bytes(data[position + 6 : position + 14], "little", signed=False)
        if granule != (1 << 64) - 1:
            last_granule = max(last_granule, granule)
        position = page_end
    if position != len(data) or last_granule <= pre_skip:
        raise ValueError("Ogg duration is unavailable")
    return math.ceil((last_granule - pre_skip) * 1000 / 48_000), "opus"


def _read_ebml_size(data: UploadBytes, position: int) -> tuple[int, int]:
    if position >= len(data) or data[position] == 0:
        raise ValueError("EBML size is invalid")
    first = data[position]
    length = 1
    marker = 0x80
    while length <= 8 and not first & marker:
        marker >>= 1
        length += 1
    if length > 8 or position + length > len(data):
        raise ValueError("EBML size is truncated")
    value = first & (marker - 1)
    for byte in data[position + 1 : position + length]:
        value = (value << 8) | byte
    return value, length


def _webm_element_payload(data: UploadBytes, identifier: bytes) -> bytes:
    position = data.find(identifier)
    if position < 0:
        raise ValueError("WebM element is missing")
    size, size_length = _read_ebml_size(data, position + len(identifier))
    start = position + len(identifier) + size_length
    end = start + size
    if size <= 0 or end > len(data):
        raise ValueError("WebM element is truncated")
    if size > 8:
        raise ValueError("WebM scalar metadata is oversized")
    return data[start:end]


def _webm_opus_metadata(data: UploadBytes) -> tuple[int, str]:
    if b"webm" not in data[:256].lower() or data.find(b"A_OPUS") < 0:
        raise ValueError("WebM Opus track is missing")
    scale = 1_000_000
    try:
        scale_payload = _webm_element_payload(data, b"\x2a\xd7\xb1")
        if len(scale_payload) > 8:
            raise ValueError("WebM timescale is invalid")
        scale = int.from_bytes(scale_payload, "big")
    except ValueError:
        pass
    duration_payload = _webm_element_payload(data, b"\x44\x89")
    if len(duration_payload) == 4:
        duration_units = struct.unpack(">f", duration_payload)[0]
    elif len(duration_payload) == 8:
        duration_units = struct.unpack(">d", duration_payload)[0]
    else:
        raise ValueError("WebM duration is invalid")
    if not math.isfinite(duration_units):
        raise ValueError("WebM duration is invalid")
    duration_ms = math.ceil(duration_units * scale / 1_000_000)
    if duration_ms <= 0:
        raise ValueError("WebM duration is invalid")
    return duration_ms, "opus"
