from __future__ import annotations

from datetime import datetime
from uuid import UUID

from pydantic import BaseModel, Field, field_validator

from orbitchat.db.models import PresencePreference


class UserResponse(BaseModel):
    id: UUID
    username: str
    display_name: str
    avatar_storage_id: UUID | None
    created_at: datetime


class PublicUserProfileResponse(UserResponse):
    bio: str | None
    banner_storage_id: UUID | None
    accent_color: str | None
    status_text: str | None
    pill_style: int | None = None
    pill_secondary_color: str | None = None


class UserProfileResponse(PublicUserProfileResponse):
    presence_preference: PresencePreference


class UpdateMeRequest(BaseModel):
    avatar_upload_id: UUID | None = None
    banner_upload_id: UUID | None = None
    display_name: str | None = Field(default=None, min_length=1, max_length=64)
    bio: str | None = Field(default=None, max_length=500)
    accent_color: str | None = Field(default=None, pattern=r"^#[0-9A-Fa-f]{6}$")
    pill_style: int | None = Field(default=None, ge=0, le=2)
    pill_secondary_color: str | None = Field(default=None, pattern=r"^#[0-9A-Fa-f]{6}$")
    presence_preference: PresencePreference | None = None
    status_text: str | None = Field(default=None, max_length=128)

    @field_validator("display_name", "bio", "status_text")
    @classmethod
    def strip_text(cls, value: str | None) -> str | None:
        if value is None:
            return None
        stripped = value.strip()
        return stripped or None


class UserSearchResponse(BaseModel):
    items: list[UserResponse]
    next_cursor: str | None = None


class PushSubscriptionRequest(BaseModel):
    token: str = Field(min_length=20, max_length=4096)
    platform: str = Field(default="android", pattern=r"^[a-z][a-z0-9_-]{1,31}$")


class PushSubscriptionResponse(BaseModel):
    registered: bool = True
