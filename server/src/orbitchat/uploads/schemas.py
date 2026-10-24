from __future__ import annotations

from datetime import datetime
from typing import Annotated, Literal, Self
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, model_validator

from orbitchat.db.models import UploadPurpose, UploadState

WaveformSample = Annotated[int, Field(ge=0, le=255)]
UploadScanStatus = Literal["clean", "not_scanned_size", "not_scanned", "pending"]


def upload_scan_status(state: UploadState, result: str | None) -> UploadScanStatus:
    if state in {UploadState.PENDING, UploadState.QUARANTINED}:
        return "pending"
    if state is UploadState.READY and result == "clamav_clean":
        return "clean"
    if state is UploadState.READY and result == "not_scanned_size":
        return "not_scanned_size"
    return "not_scanned"


class UploadPrepareRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    filename: str = Field(
        min_length=1,
        max_length=512,
        description="Display filename; the server sanitizes it and never uses it as an object key",
    )
    content_type: str = Field(
        min_length=1,
        max_length=127,
        description=(
            "Claimed MIME type; unsupported or invalid attachment media is stored as an opaque "
            "application/octet-stream download. Attachments have no application byte/type caps. "
            "Exact size and checksum are verified; malware scanning is disabled by default. "
            "Avatars and voice messages require their supported media types."
        ),
    )
    size: int = Field(
        ge=0, description="Exact byte length; empty attachments are allowed; checked on completion"
    )
    checksum_sha256: str = Field(
        pattern=r"^[0-9A-Fa-f]{64}$",
        description="Hex SHA-256 digest verified before the upload becomes ready",
    )
    purpose: Literal[UploadPurpose.ATTACHMENT, UploadPurpose.VOICE_MESSAGE, UploadPurpose.AVATAR]
    channel_id: UUID | None = Field(default=None, description="Authorized channel target")
    conversation_id: UUID | None = Field(
        default=None, description="Authorized direct-conversation target"
    )

    @model_validator(mode="after")
    def exactly_one_target(self) -> Self:
        if self.purpose is not UploadPurpose.ATTACHMENT and self.size == 0:
            raise ValueError("avatar and voice uploads must not be empty")
        if self.purpose is UploadPurpose.AVATAR:
            if self.channel_id is not None or self.conversation_id is not None:
                raise ValueError("avatars cannot have a message target")
            return self
        if (self.channel_id is None) == (self.conversation_id is None):
            raise ValueError("exactly one upload target is required")
        return self


class UploadCompleteRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    waveform: list[WaveformSample] | None = Field(
        default=None,
        max_length=256,
        description="Optional client visualization samples; duration and codec are server-verified",
    )


class VoiceMetadataResponse(BaseModel):
    duration_ms: int = Field(description="Server-verified audio duration in milliseconds")
    codec: str = Field(description="Server-detected audio codec")
    mime_type: str = Field(description="Server-detected audio MIME type")
    waveform: list[int] | None = Field(description="Optional untrusted visualization samples")


class UploadResponse(BaseModel):
    id: UUID
    state: UploadState
    purpose: UploadPurpose
    filename: str
    claimed_content_type: str
    detected_content_type: str | None
    expected_size: int
    actual_size: int | None
    checksum_sha256: str | None
    scan_status: UploadScanStatus = Field(
        default="not_scanned",
        description="Malware inspection provenance; size-exempt and unknown files are not clean",
    )
    created_at: datetime
    expires_at: datetime
    completed_at: datetime | None
    image_width: int | None
    image_height: int | None
    voice: VoiceMetadataResponse | None
    download_path: str | None = Field(
        description="Authenticated API download path when the upload is ready"
    )


class UploadPrepareResponse(UploadResponse):
    upload_method: Literal["POST"] = "POST"
    upload_url: str
    upload_fields: dict[str, str] = Field(
        description="Short-lived form fields sent unchanged with the file to upload_url"
    )


class PlaybackMetadataResponse(BaseModel):
    size: int = Field(ge=0, description="Length of the seekable playback representation")
    filename: str
    mode: Literal["faststart", "range", "transcode"]
    etag: str = Field(description="Playback representation validator; not the original SHA-256")
    block_size: Literal[1048576] = 1048576
    duration_ms: int = 0


class MessageAttachmentResponse(BaseModel):
    id: UUID
    upload_id: UUID
    position: int
    filename: str
    content_type: str
    size: int
    checksum_sha256: str
    scan_status: UploadScanStatus = Field(default="not_scanned")
    image_width: int | None
    image_height: int | None
    voice: VoiceMetadataResponse | None


class MultipartPrepareRequest(UploadPrepareRequest):
    client_nonce: UUID = Field(
        description="Stable per-selection idempotency key; persist without credentials"
    )
    part_size: int | None = Field(default=None, ge=5 * 1024 * 1024, le=128 * 1024 * 1024)


class MultipartPart(BaseModel):
    number: int = Field(ge=1, le=10000)
    size: int = Field(ge=0)
    etag: str


class MultipartResponse(BaseModel):
    protocol: Literal[2] = 2
    upload: UploadResponse
    transfer_state: Literal["uploading", "verifying", "ready", "failed", "cancelled"]
    part_size: int
    part_count: int
    parts: list[MultipartPart]
    verified_bytes: int
    error_code: str | None


class MultipartUrlsRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")
    numbers: list[Annotated[int, Field(ge=1, le=10000)]] = Field(min_length=1, max_length=32)
    retry_reason: Literal["network", "timeout", "storage_http"] | None = Field(
        default=None,
        description="Client-reported part retry telemetry; never used as integrity proof",
    )


class MultipartUrl(BaseModel):
    number: int
    url: str
    expires_at: datetime
