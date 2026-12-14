from __future__ import annotations

from typing import Any
from uuid import UUID

from sqlalchemy import and_, exists, or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    AccountState,
    Channel,
    DirectConversationParticipant,
    Message,
    Permission,
    User,
    UserBlock,
)
from orbitchat.permissions.service import evaluate_permissions
from orbitchat.realtime.schemas import RealtimeEvent


def identifier(value: Any) -> UUID | None:
    try:
        return UUID(str(value)) if value is not None else None
    except ValueError:
        return None


async def project_event(
    session: AsyncSession, user_id: UUID, event: RealtimeEvent
) -> RealtimeEvent:
    """Recheck the resource immediately before exposure, retaining durable sequence.

    Existing desktop/Android clients ACK durable heartbeat envelopes and ignore
    their body. A denied event never exposes its original resource or payload.
    No mutation locks or connection are held during WebSocket transport I/O.
    """
    allowed = await event_allowed(session, user_id, event)
    if allowed:
        return event
    return event.model_copy(update={"type": "connection.heartbeat", "data": {}})


async def event_allowed(session: AsyncSession, user_id: UUID, event: RealtimeEvent) -> bool:
    data = event.data
    if event.type == "user.profile_updated":
        profile = data.get("user")
        target_id = identifier(profile.get("id")) if isinstance(profile, dict) else None
        if target_id is None:
            return False
        # A queued/replayed update can outlive the relationship which allowed
        # fanout. Apply the public-profile boundary at delivery time as well.
        blocked = exists().where(
            or_(
                and_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == target_id),
                and_(UserBlock.blocker_id == target_id, UserBlock.blocked_id == user_id),
            )
        )
        visible = await session.scalar(
            select(User.id).where(User.id == target_id, User.state == AccountState.ACTIVE, ~blocked)
        )
        return visible is not None
    if event.type == "channel.deleted":
        # This is an invalidation, including after hard deletion; never forward
        # arbitrary additional channel metadata to a former viewer.
        event.data = {
            key: data[key] for key in ("server_id", "channel_id") if identifier(data.get(key))
        }
        return True
    protected = event.type.startswith(("message.", "reaction.", "typing.", "channel.")) or (
        (event.type == "conversation.updated" and "last_delivered_message_id" in data)
        or event.type in {"read_state.updated", "voice_channel.membership_changed"}
    )
    if not protected:
        return True
    channel_id = identifier(data.get("channel_id"))
    conversation_id = identifier(data.get("conversation_id") or data.get("direct_conversation_id"))
    snapshot = data.get("message")
    message_id = identifier(data.get("message_id"))
    if isinstance(snapshot, dict):
        message_id = identifier(snapshot.get("id"))
        channel_id = identifier(snapshot.get("channel_id")) or channel_id
        conversation_id = identifier(snapshot.get("direct_conversation_id")) or conversation_id
    if message_id is not None:
        message = await session.get(Message, message_id, populate_existing=True)
        if message is None:
            return False
        channel_id = channel_id or message.channel_id
        conversation_id = conversation_id or message.direct_conversation_id
        if message.deleted_at is not None and event.type != "message.deleted":
            return False
    scope = data.get("scope")
    if isinstance(scope, str):
        if scope.startswith("c:"):
            channel_id = identifier(scope[2:])
        elif scope.startswith("d:"):
            conversation_id = identifier(scope[2:])
    if channel_id is not None:
        channel = await session.get(Channel, channel_id, populate_existing=True)
        if channel is None:
            return False
        try:
            permissions = await evaluate_permissions(
                session, server_id=channel.server_id, user_id=user_id, channel=channel, fresh=True
            )
        except ApiError:
            return False
        return permissions.has(Permission.VIEW_CHANNEL)
    if conversation_id is not None:
        participants = set(
            await session.scalars(
                select(DirectConversationParticipant.user_id).where(
                    DirectConversationParticipant.conversation_id == conversation_id
                )
            )
        )
        if user_id not in participants:
            return False
        blocked = await session.scalar(
            select(UserBlock.blocker_id).where(
                UserBlock.blocker_id.in_(participants), UserBlock.blocked_id.in_(participants)
            )
        )
        return blocked is None
    return False
