from __future__ import annotations

from datetime import datetime
from typing import Literal, Self
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from orbitchat.uploads.schemas import MessageAttachmentResponse
from orbitchat.users.schemas import UserResponse


class MessageCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    content: str | None = Field(default=None, min_length=1, max_length=4000)
    reply_to_id: UUID | None = None
    client_nonce: str | None = Field(default=None, min_length=1, max_length=128)
    attachment_ids: list[UUID] = Field(
        default_factory=list[UUID],
        max_length=10,
        description="Ordered ready upload IDs owned by the author and prepared for this target",
    )

    @field_validator("content")
    @classmethod
    def content_must_not_be_blank(cls, value: str | None) -> str | None:
        if value is None:
            return None
        cleaned = value.strip()
        if not cleaned:
            raise ValueError("message content cannot be blank")
        return cleaned

    @model_validator(mode="after")
    def content_or_attachment_required(self) -> Self:
        if self.content is None and not self.attachment_ids:
            raise ValueError("message content or an attachment is required")
        if len(set(self.attachment_ids)) != len(self.attachment_ids):
            raise ValueError("attachment IDs must be unique")
        return self


class MessageUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    content: str = Field(min_length=1, max_length=4000)

    @field_validator("content")
    @classmethod
    def content_must_not_be_blank(cls, value: str) -> str:
        cleaned = value.strip()
        if not cleaned:
            raise ValueError("message content cannot be blank")
        return cleaned


class ReactionCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    emoji: str = Field(
        min_length=1,
        max_length=64,
        examples=["👍"],
        description=(
            "Unicode palette: ✨ 🌿 💫 👍 ❤️ 🎉 😺 🚀 👋 🔥 😂 👎. "
            "Whitespace is stripped and ❤ is normalized to ❤️."
        ),
    )

    @field_validator("emoji")
    @classmethod
    def emoji_must_not_be_blank(cls, value: str) -> str:
        cleaned = value.strip()
        if not cleaned:
            raise ValueError("emoji cannot be blank")
        # A deliberately bounded Unicode palette; markup/custom uploads are not reactions.
        if cleaned == "❤":
            cleaned = "❤️"
        if cleaned not in {"✨", "🌿", "💫", "👍", "❤️", "🎉", "😺", "🚀", "👋", "🔥", "😂", "👎"}:
            raise ValueError("Choose a supported Unicode emoji")
        return cleaned


class ReactionResponse(BaseModel):
    user_id: UUID
    emoji: str
    created_at: datetime


class ReplyPreview(BaseModel):
    id: UUID
    author_id: UUID | None = None
    author_name: str = "Unavailable user"
    excerpt: str = ""
    unavailable: bool = False


class ReactionUserResponse(BaseModel):
    user_id: UUID
    user: UserResponse | None


class ReactionUsersResponse(BaseModel):
    items: list[ReactionUserResponse]
    next_cursor: str | None = None


class MessageResponse(BaseModel):
    id: UUID
    author_id: UUID | None
    direct_conversation_id: UUID | None
    channel_id: UUID | None
    content: str | None
    reply_to_id: UUID | None
    created_at: datetime
    edited_at: datetime | None
    deleted_at: datetime | None
    idempotency_key: str
    client_nonce: str | None
    reply: ReplyPreview | None = None
    reactions_revision: int = 0
    is_pinned: bool = False
    reactions: list[ReactionResponse]
    attachments: list[MessageAttachmentResponse]


class MessagesResponse(BaseModel):
    items: list[MessageResponse]
    next_cursor: str | None


class MessagePinResponse(BaseModel):
    message_id: UUID
    is_pinned: bool
    pinned_at: datetime | None


class PinnedMessageResult(BaseModel):
    message_id: UUID
    scope_id: UUID
    scope_kind: Literal["channel", "conversation"]
    scope_name: str
    server_id: UUID | None
    server_name: str | None
    author_id: UUID | None
    author: UserResponse | None
    created_at: datetime
    content: str | None
    deleted_at: datetime | None
    pinned_at: datetime


class PinnedMessagesResponse(BaseModel):
    items: list[PinnedMessageResult]
    next_cursor: str | None = None


class MessageSearchAttachmentSummary(BaseModel):
    filename: str
    kind: Literal["image", "audio", "video", "file"]


class MessageSearchResult(BaseModel):
    message_id: UUID
    channel_id: UUID | None
    direct_conversation_id: UUID | None
    server_id: UUID | None = Field(description="Community server of a channel result")
    server_name: str | None = None
    scope_name: str = Field(description="Channel name or the other conversation participants")
    author_id: UUID | None
    author: UserResponse | None = Field(description="Null for deleted, inactive or blocked authors")
    created_at: datetime
    edited_at: datetime | None
    excerpt: str = Field(description="Plain-text window around the first match, max 200 chars")
    attachment_count: int = 0
    attachment_summaries: list[MessageSearchAttachmentSummary] = Field(
        default_factory=list[MessageSearchAttachmentSummary]
    )


class MessageSearchResponse(BaseModel):
    items: list[MessageSearchResult]
    next_cursor: str | None


class UnreadStateResponse(BaseModel):
    unread_count: int
    last_read_message_id: UUID | None


class ReadStateUpdate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    last_read_message_id: UUID


class ReadStateResponse(BaseModel):
    id: UUID
    user_id: UUID
    direct_conversation_id: UUID | None
    channel_id: UUID | None
    last_read_message_id: UUID | None
    last_read_at: datetime
