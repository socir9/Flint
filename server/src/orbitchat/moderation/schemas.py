from __future__ import annotations

import unicodedata
from datetime import datetime
from enum import StrEnum
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, field_validator

REASON_MAX_LENGTH = 512
TIMEOUT_MIN_SECONDS = 60
TIMEOUT_MAX_SECONDS = 28 * 24 * 60 * 60
_BIDI_CONTROLS = frozenset(
    "\u061c\u200e\u200f\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069"
)


class ModerationAction(StrEnum):
    KICK = "member.kicked"
    BAN = "member.banned"
    UNBAN = "member.unbanned"
    TIMEOUT = "member.timed_out"
    TIMEOUT_REMOVED = "member.timeout_removed"
    MESSAGE_DELETE = "message.moderator_deleted"


def validated_reason(value: str | None) -> str | None:
    """Normalize an optional moderator reason, rejecting invisible or control characters."""
    if value is None:
        return None
    if any(
        character in _BIDI_CONTROLS or unicodedata.category(character) in {"Cc", "Co", "Cs"}
        for character in value
    ):
        raise ValueError("reason contains unsupported control characters")
    normalized = " ".join(value.split())
    if not normalized:
        return None
    if len(normalized) > REASON_MAX_LENGTH:
        raise ValueError(f"reason must be at most {REASON_MAX_LENGTH} characters")
    return normalized


class _ReasonPayload(BaseModel):
    model_config = ConfigDict(extra="forbid")

    reason: str | None = Field(
        default=None,
        max_length=REASON_MAX_LENGTH * 2,
        description="Optional moderator note; whitespace is collapsed and control characters "
        "are rejected. Stored for moderators, never delivered to the target.",
        examples=["Repeated spam after a warning"],
    )

    @field_validator("reason")
    @classmethod
    def normalize_reason(cls, value: str | None) -> str | None:
        return validated_reason(value)


class MemberKickRequest(_ReasonPayload):
    pass


class MemberBanRequest(_ReasonPayload):
    pass


class MemberUnbanRequest(_ReasonPayload):
    pass


class BanIdentity(BaseModel):
    id: UUID
    username: str
    display_name: str


class ServerBanResponse(BaseModel):
    id: UUID
    server_id: UUID
    user: BanIdentity
    moderator: BanIdentity | None
    reason: str | None
    created_at: datetime


class ServerBanPage(BaseModel):
    items: list[ServerBanResponse]
    next_cursor: str | None


class MemberTimeoutRequest(_ReasonPayload):
    duration_seconds: int = Field(
        ge=TIMEOUT_MIN_SECONDS,
        le=TIMEOUT_MAX_SECONDS,
        description="Timeout length; expiry is computed from server time",
        examples=[3600],
    )


class MemberTimeoutRemoveRequest(_ReasonPayload):
    pass


class ModeratorMessageDeleteRequest(_ReasonPayload):
    pass
