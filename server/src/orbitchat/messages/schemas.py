from __future__ import annotations

from datetime import datetime
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field, field_validator


class MessageCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")

    content: str = Field(min_length=1, max_length=4000)
    reply_to_id: UUID | None = None
    client_nonce: str | None = Field(default=None, min_length=1, max_length=128)

    @field_validator("content")
    @classmethod
    def content_must_not_be_blank(cls, value: str) -> str:
        cleaned = value.strip()
        if not cleaned:
            raise ValueError("message content cannot be blank")
        return cleaned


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

    emoji: str = Field(min_length=1, max_length=64)

    @field_validator("emoji")
    @classmethod
    def emoji_must_not_be_blank(cls, value: str) -> str:
        cleaned = value.strip()
        if not cleaned:
            raise ValueError("emoji cannot be blank")
        return cleaned


class ReactionResponse(BaseModel):
    user_id: UUID
    emoji: str
    created_at: datetime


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
    reactions: list[ReactionResponse]


class MessagesResponse(BaseModel):
    items: list[MessageResponse]
    next_cursor: str | None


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
