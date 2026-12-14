from __future__ import annotations

from datetime import datetime
from typing import Any, Self
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from orbitchat.db.models import (
    ALL_PERMISSIONS,
    ChannelType,
    MembershipState,
    OverrideTargetType,
)
from orbitchat.moderation.schemas import REASON_MAX_LENGTH, validated_reason
from orbitchat.users.schemas import UserResponse


class ServerCapabilities(BaseModel):
    create_invites: bool
    manage_channels: bool
    manage_roles: bool
    manage_invites: bool
    manage_messages: bool
    manage_messages_channel_ids: list[UUID] = Field(
        description="Channels where the caller may delete other members' messages"
    )
    kick_members: bool
    ban_members: bool
    moderate_members: bool
    view_audit_log: bool
    timeout_until: datetime | None = Field(
        description="Server-time expiry of the caller's active timeout"
    )
    server_time: datetime = Field(
        description="Server clock when evaluated, so clients can schedule timeout refreshes"
    )


class ServerCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=100, examples=["Orbital Station"])
    description: str | None = Field(default=None, max_length=1000)


class ServerUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str | None = Field(default=None, min_length=1, max_length=100)
    description: str | None = Field(default=None, max_length=1000)


class ServerResponse(BaseModel):
    id: UUID
    owner_id: UUID
    name: str
    description: str | None
    icon_storage_id: UUID | None
    created_at: datetime
    updated_at: datetime


class ServersResponse(BaseModel):
    items: list[ServerResponse]


class ServerMemberResponse(BaseModel):
    id: UUID
    server_id: UUID
    user: UserResponse
    nickname: str | None
    joined_at: datetime
    state: MembershipState
    role_ids: list[UUID]
    timeout_until: datetime | None = Field(
        description="Server-time expiry of an active timeout; null when not restricted"
    )


class ServerMembersResponse(BaseModel):
    items: list[ServerMemberResponse]


class ServerMembersPage(ServerMembersResponse):
    next_cursor: str | None


class ServerMemberUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    nickname: str | None = Field(default=None, max_length=64)
    state: MembershipState | None = None


class RoleCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str = Field(min_length=1, max_length=64)
    permissions: int = Field(default=0, ge=0, le=ALL_PERMISSIONS)


class RoleUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str | None = Field(default=None, min_length=1, max_length=64)
    permissions: int | None = Field(default=None, ge=0, le=ALL_PERMISSIONS)
    position: int | None = Field(default=None, ge=1)


class RoleResponse(BaseModel):
    id: UUID
    server_id: UUID
    name: str
    position: int
    permissions: int
    managed: bool
    created_at: datetime
    updated_at: datetime


class RolesResponse(BaseModel):
    items: list[RoleResponse]


class ChannelMediaSettings(BaseModel):
    model_config = ConfigDict(extra="forbid")

    video_enabled: bool = True
    screen_share_enabled: bool = True
    max_participants: int | None = Field(default=None, ge=2, le=500)
    bitrate_kbps: int | None = Field(default=None, ge=8, le=512)


class ChannelCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    type: ChannelType
    name: str = Field(min_length=1, max_length=100)
    topic: str | None = Field(default=None, max_length=1024)
    category_id: UUID | None = None
    position: int | None = Field(default=None, ge=0)
    is_private: bool = False
    media_settings: ChannelMediaSettings = Field(default_factory=ChannelMediaSettings)
    slowmode_seconds: int = Field(default=0, ge=0, le=21600)


class ChannelUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    name: str | None = Field(default=None, min_length=1, max_length=100)
    topic: str | None = Field(default=None, max_length=1024)
    category_id: UUID | None = None
    position: int | None = Field(default=None, ge=0)
    is_private: bool | None = None
    media_settings: ChannelMediaSettings | None = None
    slowmode_seconds: int | None = Field(default=None, ge=0, le=21600)
    reason: str | None = Field(default=None, max_length=REASON_MAX_LENGTH * 2)

    @field_validator("reason")
    @classmethod
    def normalize_reason(cls, value: str | None) -> str | None:
        return validated_reason(value)


class ChannelResponse(BaseModel):
    id: UUID
    server_id: UUID
    type: ChannelType
    name: str
    topic: str | None
    category_id: UUID | None
    position: int
    is_private: bool
    media_settings: dict[str, Any]
    slowmode_seconds: int
    created_at: datetime
    updated_at: datetime


class ChannelsResponse(BaseModel):
    items: list[ChannelResponse]


class PermissionOverrideRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")

    allow_permissions: int = Field(default=0, ge=0, le=ALL_PERMISSIONS)
    deny_permissions: int = Field(default=0, ge=0, le=ALL_PERMISSIONS)

    @model_validator(mode="after")
    def require_disjoint_bits(self) -> Self:
        if self.allow_permissions & self.deny_permissions:
            raise ValueError("allowed and denied permission bits must be disjoint")
        return self


class PermissionOverrideResponse(BaseModel):
    id: UUID
    channel_id: UUID
    target_type: OverrideTargetType
    target_id: UUID
    allow_permissions: int
    deny_permissions: int


class InviteCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    channel_id: UUID | None = None
    expires_in_seconds: int | None = Field(default=86_400, ge=300, le=604_800)
    max_uses: int | None = Field(default=None, ge=1, le=10_000)


class InviteResponse(BaseModel):
    id: UUID
    code: str
    server: ServerResponse
    channel_id: UUID | None
    creator_id: UUID
    created_at: datetime
    expires_at: datetime | None
    max_uses: int | None
    uses: int


class InvitesResponse(BaseModel):
    items: list[InviteResponse]


class InviteJoinResponse(BaseModel):
    server: ServerResponse
    member: ServerMemberResponse
