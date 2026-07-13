from __future__ import annotations

from datetime import datetime
from typing import Literal
from uuid import UUID

from pydantic import BaseModel, Field

from orbitchat.db.models import FriendRequestState
from orbitchat.users.schemas import UserResponse


class FriendRequestCreate(BaseModel):
    recipient_id: UUID = Field(description="User to invite to a friendship")


class FriendRequestResponse(BaseModel):
    id: UUID
    sender: UserResponse
    recipient: UserResponse
    direction: Literal["incoming", "outgoing"]
    state: FriendRequestState
    created_at: datetime
    responded_at: datetime | None


class FriendRequestsResponse(BaseModel):
    items: list[FriendRequestResponse]


class FriendResponse(BaseModel):
    user: UserResponse
    created_at: datetime


class FriendsResponse(BaseModel):
    items: list[FriendResponse]


class BlockResponse(BaseModel):
    user: UserResponse
    created_at: datetime


class BlocksResponse(BaseModel):
    items: list[BlockResponse]


class DirectConversationCreate(BaseModel):
    participant_id: UUID = Field(description="The other participant in the one-to-one conversation")


class DirectConversationResponse(BaseModel):
    id: UUID
    participants: list[UserResponse]
    created_at: datetime
    last_activity_at: datetime


class DirectConversationsResponse(BaseModel):
    items: list[DirectConversationResponse]
