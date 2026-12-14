from __future__ import annotations

from datetime import datetime
from enum import StrEnum
from typing import Literal, Self
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, model_validator

from orbitchat.db.models import MediaResourceType


class MediaPublishSource(StrEnum):
    MICROPHONE = "microphone"
    CAMERA = "camera"
    SCREEN_SHARE = "screen_share"
    SCREEN_SHARE_AUDIO = "screen_share_audio"


def _empty_sources() -> list[MediaPublishSource]:
    return []


class MediaTokenRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    resource_type: MediaResourceType
    resource_id: UUID = Field(
        description="Voice channel ID for voice_channel, or DM ID for direct_call"
    )
    publish_sources: list[MediaPublishSource] = Field(
        default_factory=_empty_sources,
        max_length=4,
        description="Exact LiveKit track sources requested; empty creates a subscribe-only token",
    )

    video_receive_codecs: list[Literal["h264", "h265", "av1", "vp8", "vp9"]] | None = Field(
        default=None,
        max_length=5,
        description="Optional native decoder capabilities, relayed in scoped LiveKit attributes",
    )

    @model_validator(mode="after")
    def validate_sources(self) -> Self:
        if len(set(self.publish_sources)) != len(self.publish_sources):
            raise ValueError("publish sources must be unique")
        if (
            MediaPublishSource.SCREEN_SHARE_AUDIO in self.publish_sources
            and MediaPublishSource.SCREEN_SHARE not in self.publish_sources
        ):
            raise ValueError("screen_share_audio requires screen_share")
        if self.video_receive_codecs is not None and len(set(self.video_receive_codecs)) != len(
            self.video_receive_codecs
        ):
            raise ValueError("video receive codecs must be unique")
        return self


class MediaTokenResponse(BaseModel):
    server_url: str = Field(description="Public LiveKit WebSocket URL")
    participant_token: str = Field(description="Short-lived LiveKit join JWT")
    room_name: str
    participant_identity: str
    resource_type: MediaResourceType
    resource_id: UUID
    publish_sources: list[MediaPublishSource]
    expires_at: datetime
