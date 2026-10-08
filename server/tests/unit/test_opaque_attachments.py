from __future__ import annotations

import io

import pytest

from orbitchat.db.models import UploadPurpose
from orbitchat.uploads.validation import (
    FileBytes,
    UploadInspection,
    UploadValidationError,
    inspect_upload,
    inspect_upload_file,
    validate_claim,
)


@pytest.mark.parametrize(
    ("filename", "expected"),
    [
        ("project.zip", "project.zip"),
        ("application.exe", "application.exe"),
        ("notes.html", "notes.html"),
        ("model.gguf", "model.gguf"),
        ("README", "README"),
        ("../../CON?.bin", "_.._CON_.bin"),
    ],
)
def test_opaque_attachment_claim_accepts_any_sanitized_filename(
    filename: str, expected: str
) -> None:
    assert validate_claim(
        filename, "APPLICATION/OCTET-STREAM; charset=binary", UploadPurpose.ATTACHMENT
    ) == (expected, "application/octet-stream")


@pytest.mark.parametrize(
    "payload",
    [
        b"PK\x03\x04archive bytes\x00\xff",
        b"MZexecutable fixture\x00\xff",
        b"<html><script>never inline</script></html>",
        b"\x89PNG\r\n\x1a\nmalformed image kept opaque",
        b"\xff\x00unrecognized bytes",
    ],
)
def test_opaque_attachment_retains_bytes_without_inventing_media_metadata(payload: bytes) -> None:
    expected = UploadInspection(content_type="application/octet-stream")
    assert inspect_upload(payload, "application/octet-stream", UploadPurpose.ATTACHMENT) == expected
    source = io.BytesIO(payload)
    assert (
        inspect_upload_file(source, "application/octet-stream", UploadPurpose.ATTACHMENT)
        == expected
    )
    assert source.getvalue() == payload


def test_large_opaque_file_inspection_does_not_read_or_decode_its_body() -> None:
    class NoBodyReads(io.BytesIO):
        def read(self, size: int | None = -1) -> bytes:
            raise AssertionError("opaque attachment must not be parsed or decoded")

    source = NoBodyReads(b"\x00\xff" * (64 * 1024 + 1))
    assert inspect_upload(
        FileBytes(source), "application/octet-stream", UploadPurpose.ATTACHMENT
    ) == UploadInspection(content_type="application/octet-stream")


@pytest.mark.parametrize("purpose", [UploadPurpose.AVATAR, UploadPurpose.VOICE_MESSAGE])
def test_opaque_type_cannot_bypass_avatar_or_voice_validation(purpose: UploadPurpose) -> None:
    with pytest.raises(UploadValidationError):
        validate_claim("payload.bin", "application/octet-stream", purpose)
    with pytest.raises(UploadValidationError):
        inspect_upload(b"opaque", "application/octet-stream", purpose)
    with pytest.raises(UploadValidationError):
        inspect_upload_file(io.BytesIO(b"opaque"), "application/octet-stream", purpose)


def test_known_media_claims_still_require_their_existing_extension_and_byte_validation() -> None:
    with pytest.raises(UploadValidationError, match="extension"):
        validate_claim("payload.exe", "image/png", UploadPurpose.ATTACHMENT)
    with pytest.raises(UploadValidationError, match="do not match"):
        inspect_upload(b"MZnot a png", "image/png", UploadPurpose.ATTACHMENT)
    with pytest.raises(UploadValidationError, match="do not match"):
        inspect_upload_file(io.BytesIO(b"PKnot an mp4"), "video/mp4", UploadPurpose.ATTACHMENT)
