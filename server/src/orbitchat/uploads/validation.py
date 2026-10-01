from __future__ import annotations

import io
import math
import struct
import unicodedata
import wave
from dataclasses import dataclass
from pathlib import PurePath
from typing import cast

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
    "image/webp": frozenset({".webp"}),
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
    if normalized_type not in MIME_EXTENSIONS:
        raise UploadValidationError("mime_not_allowed", "This file type is not allowed")
    if purpose is UploadPurpose.VOICE_MESSAGE and normalized_type not in VOICE_MIME_TYPES:
        raise UploadValidationError(
            "voice_mime_not_allowed", "Voice messages must use WAV, Ogg Opus, or WebM Opus"
        )
    if purpose is UploadPurpose.AVATAR and normalized_type not in {"image/png", "image/jpeg"}:
        raise UploadValidationError("avatar_mime_not_allowed", "Avatars must be PNG or JPEG")
    suffix = PurePath(safe_filename).suffix.casefold()
    if suffix and suffix not in MIME_EXTENSIONS[normalized_type]:
        raise UploadValidationError(
            "extension_mismatch", "Filename extension does not match the claimed file type"
        )
    return safe_filename, normalized_type


def inspect_upload(
    data: bytes, claimed_content_type: str, purpose: UploadPurpose
) -> UploadInspection:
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
        if detected not in {"image/png", "image/jpeg"} or len(data) > 5 * 1024 * 1024:
            raise UploadValidationError("avatar_invalid", "Avatars must be PNG or JPEG up to 5 MiB")
        if width is None or height is None or max(width, height) > 4096:
            raise UploadValidationError(
                "avatar_dimensions_invalid", "Avatars must be at most 4096 by 4096 pixels"
            )
        try:
            with Image.open(io.BytesIO(data)) as image:
                image.verify()
            with Image.open(io.BytesIO(data)) as image:
                image.load()
        except (OSError, ValueError, UnidentifiedImageError, Image.DecompressionBombError) as exc:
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


def _detect_content_type(data: bytes, claimed_content_type: str) -> str:
    if claimed_content_type == "text/plain":
        if b"\x00" in data:
            return "application/octet-stream"
        try:
            data.decode("utf-8")
        except UnicodeDecodeError:
            return "application/octet-stream"
        return "text/plain"
    kind = filetype.guess(data)
    if kind is None:
        return "application/octet-stream"
    detected = normalize_content_type(cast(str, kind.mime))
    aliases = {
        "audio/x-wav": "audio/wav",
        "image/jpg": "image/jpeg",
    }
    detected = aliases.get(detected, detected)
    if claimed_content_type == "audio/webm" and detected == "video/webm" and b"A_OPUS" in data:
        return "audio/webm"
    return detected


def _image_dimensions(data: bytes, content_type: str) -> tuple[int, int]:
    try:
        if content_type == "image/png" and data.startswith(b"\x89PNG\r\n\x1a\n"):
            return struct.unpack(">II", data[16:24])
        if content_type == "image/gif" and data[:6] in {b"GIF87a", b"GIF89a"}:
            return struct.unpack("<HH", data[6:10])
        if content_type == "image/jpeg":
            return _jpeg_dimensions(data)
        if content_type == "image/webp":
            with Image.open(io.BytesIO(data)) as image:
                dimensions = image.size
                image.verify()
                return dimensions
    except (IndexError, struct.error, OSError, ValueError, Image.DecompressionBombError):
        pass
    raise UploadValidationError("image_metadata_invalid", "Image dimensions could not be read")


def _jpeg_dimensions(data: bytes) -> tuple[int, int]:
    if not data.startswith(b"\xff\xd8"):
        raise UploadValidationError("image_metadata_invalid", "JPEG header is invalid")
    position = 2
    start_of_frame = {0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF}
    while position + 4 <= len(data):
        if data[position] != 0xFF:
            position += 1
            continue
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


def _audio_metadata(data: bytes, content_type: str) -> tuple[int, str]:
    try:
        if content_type == "audio/wav":
            with wave.open(io.BytesIO(data), "rb") as audio:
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


def _ogg_opus_metadata(data: bytes) -> tuple[int, str]:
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


def _read_ebml_size(data: bytes, position: int) -> tuple[int, int]:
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


def _webm_element_payload(data: bytes, identifier: bytes) -> bytes:
    position = data.find(identifier)
    if position < 0:
        raise ValueError("WebM element is missing")
    size, size_length = _read_ebml_size(data, position + len(identifier))
    start = position + len(identifier) + size_length
    end = start + size
    if size <= 0 or end > len(data):
        raise ValueError("WebM element is truncated")
    return data[start:end]


def _webm_opus_metadata(data: bytes) -> tuple[int, str]:
    if b"webm" not in data[:256].lower() or b"A_OPUS" not in data:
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
