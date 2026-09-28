from __future__ import annotations

from datetime import datetime
from enum import StrEnum
from typing import Any, Literal, Self
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, model_validator

EVENT_TYPES = frozenset(
    {
        "connection.ready",
        "connection.error",
        "connection.heartbeat",
        "connection.resync_required",
        "presence.changed",
        "typing.started",
        "typing.stopped",
        "friend.requested",
        "friend.request.accepted",
        "friend.request.rejected",
        "friend.removed",
        "user.blocked",
        "user.profile_updated",
        "conversation.created",
        "conversation.updated",
        "message.created",
        "message.updated",
        "message.deleted",
        "message.pin_updated",
        "reaction.added",
        "reaction.removed",
        "read_state.updated",
        "server.updated",
        "member.joined",
        "member.updated",
        "member.left",
        "channel.created",
        "channel.updated",
        "channel.deleted",
        "role.updated",
        "call.state_changed",
        "voice_channel.membership_changed",
    }
)


class PresenceStatus(StrEnum):
    ONLINE = "online"
    IDLE = "idle"
    DO_NOT_DISTURB = "dnd"
    INVISIBLE = "invisible"
    OFFLINE = "offline"


class RealtimeEvent(BaseModel):
    model_config = ConfigDict(extra="forbid")

    version: Literal[1] = 1
    event_id: UUID
    type: str
    sequence: int = Field(ge=0)
    occurred_at: datetime
    data: dict[str, Any]

    @model_validator(mode="after")
    def type_is_registered(self) -> Self:
        if self.type not in EVENT_TYPES:
            raise ValueError("unregistered realtime event type")
        return self


class RealtimeError(BaseModel):
    model_config = ConfigDict(extra="forbid")

    version: Literal[1] = 1
    code: str
    message: str
    request_id: str
    details: dict[str, Any] | None = None


class ClientCommand(BaseModel):
    model_config = ConfigDict(extra="forbid")

    op: Literal["ack", "heartbeat", "presence.update", "typing.start", "typing.stop"]
    sequence: int | None = Field(default=None, ge=0)
    status: PresenceStatus | None = None
    channel_id: UUID | None = None
    conversation_id: UUID | None = None
    request_id: str | None = Field(default=None, min_length=1, max_length=128)

    @model_validator(mode="after")
    def fields_match_operation(self) -> Self:
        if self.op == "ack" and self.sequence is None:
            raise ValueError("ack requires sequence")
        if self.op == "presence.update" and self.status is None:
            raise ValueError("presence.update requires status")
        if self.op.startswith("typing.") and (
            (self.channel_id is None) == (self.conversation_id is None)
        ):
            raise ValueError("typing commands require exactly one target")
        return self
