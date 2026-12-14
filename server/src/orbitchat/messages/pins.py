from __future__ import annotations

from collections.abc import Sequence
from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import and_, or_, select
from sqlalchemy.engine import Row
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import (
    AccountState,
    CommunityServer,
    DirectConversationParticipant,
    Message,
    MessagePin,
    Permission,
    User,
    UserBlock,
    UserProfile,
)
from orbitchat.messages.schemas import (
    MessagePinResponse,
    PinnedMessageResult,
    PinnedMessagesResponse,
)
from orbitchat.messages.service import MessageScope, MessageService
from orbitchat.permissions.service import evaluate_permissions
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.users.schemas import UserResponse


class MessagePinService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings
        self.messages = MessageService(session, settings)

    async def _message_scope(
        self,
        user_id: UUID,
        message_id: UUID,
        *,
        interactive: bool,
        require_manage: bool,
    ) -> tuple[Message, MessageScope]:
        message = await self.session.scalar(
            select(Message).where(Message.id == message_id).with_for_update()
        )
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self.messages.scope_for_message(user_id, message, interactive=interactive)
        if scope.channel is not None and require_manage:
            permissions = await evaluate_permissions(
                self.session,
                server_id=scope.channel.server_id,
                user_id=user_id,
                channel=scope.channel,
            )
            if not permissions.has(Permission.MANAGE_MESSAGES):
                raise ApiError(403, "permission_denied", "Message pin permission denied")
        return message, scope

    async def pin(self, user_id: UUID, message_id: UUID) -> MessagePinResponse:
        message, scope = await self._message_scope(
            user_id, message_id, interactive=True, require_manage=True
        )
        if message.deleted_at is not None:
            raise ApiError(409, "message_deleted", "Deleted messages cannot be pinned")
        existing = await self.session.get(MessagePin, message.id)
        if existing is not None:
            return MessagePinResponse(
                message_id=message.id, is_pinned=True, pinned_at=existing.pinned_at
            )
        now = datetime.now(UTC)
        self.session.add(MessagePin(message_id=message.id, pinned_by_id=user_id, pinned_at=now))
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.pin_updated",
            occurred_at=now,
            data=self._event_data(message, scope, is_pinned=True, pinned_at=now),
        )
        await self.session.commit()
        return MessagePinResponse(message_id=message.id, is_pinned=True, pinned_at=now)

    async def unpin(self, user_id: UUID, message_id: UUID) -> None:
        message, scope = await self._message_scope(
            user_id, message_id, interactive=True, require_manage=True
        )
        pin = await self.session.get(MessagePin, message.id)
        if pin is None:
            return
        now = datetime.now(UTC)
        await self.session.delete(pin)
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.pin_updated",
            occurred_at=now,
            data=self._event_data(message, scope, is_pinned=False, pinned_at=None),
        )
        await self.session.commit()

    async def list_channel(
        self, user_id: UUID, channel_id: UUID, *, limit: int, cursor: str | None
    ) -> PinnedMessagesResponse:
        scope = await self.messages.channel_scope(
            user_id, channel_id, interactive=False, include_recipients=False
        )
        return await self._list(user_id, scope, limit=limit, cursor=cursor)

    async def list_conversation(
        self, user_id: UUID, conversation_id: UUID, *, limit: int, cursor: str | None
    ) -> PinnedMessagesResponse:
        scope = await self.messages.direct_scope(user_id, conversation_id, interactive=False)
        return await self._list(user_id, scope, limit=limit, cursor=cursor)

    async def _list(
        self, user_id: UUID, scope: MessageScope, *, limit: int, cursor: str | None
    ) -> PinnedMessagesResponse:
        position: tuple[datetime, UUID] | None = None
        if cursor is not None:
            payload = decode_cursor(cursor, self.settings)
            try:
                if payload["scope"] != scope.key:
                    raise ValueError("cursor scope mismatch")
                pinned_at = datetime.fromisoformat(payload["pinned_at"])
                if pinned_at.tzinfo is None:
                    raise ValueError("cursor time must include a timezone")
                position = (pinned_at, UUID(payload["message_id"]))
            except (KeyError, ValueError) as exc:
                raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
        statement = (
            select(MessagePin, Message)
            .join(Message, Message.id == MessagePin.message_id)
            .where(Message.scope_key == scope.key)
        )
        if position is not None:
            statement = statement.where(
                or_(
                    MessagePin.pinned_at < position[0],
                    and_(
                        MessagePin.pinned_at == position[0],
                        MessagePin.message_id < position[1],
                    ),
                )
            )
        rows = list(
            (
                await self.session.execute(
                    statement.order_by(
                        MessagePin.pinned_at.desc(), MessagePin.message_id.desc()
                    ).limit(limit + 1)
                )
            ).all()
        )
        selected = rows[:limit]
        next_cursor = None
        if len(rows) > limit and selected:
            pin, _message = selected[-1]
            next_cursor = encode_cursor(
                {
                    "scope": scope.key,
                    "pinned_at": pin.pinned_at.isoformat(),
                    "message_id": str(pin.message_id),
                },
                self.settings,
            )
        return PinnedMessagesResponse(
            items=await self._results(user_id, scope, selected), next_cursor=next_cursor
        )

    async def _results(
        self,
        user_id: UUID,
        scope: MessageScope,
        rows: Sequence[Row[tuple[MessagePin, Message]]],
    ) -> list[PinnedMessageResult]:
        if not rows:
            return []
        messages = [message for _pin, message in rows]
        author_ids = {message.author_id for message in messages if message.author_id is not None}
        if scope.conversation is not None:
            author_ids.update(
                (
                    await self.session.scalars(
                        select(DirectConversationParticipant.user_id).where(
                            DirectConversationParticipant.conversation_id == scope.conversation.id
                        )
                    )
                ).all()
            )
        blocked_ids: set[UUID] = set()
        if author_ids:
            blocked_pairs = (
                await self.session.execute(
                    select(UserBlock.blocker_id, UserBlock.blocked_id).where(
                        or_(
                            and_(
                                UserBlock.blocker_id == user_id,
                                UserBlock.blocked_id.in_(author_ids),
                            ),
                            and_(
                                UserBlock.blocked_id == user_id,
                                UserBlock.blocker_id.in_(author_ids),
                            ),
                        )
                    )
                )
            ).all()
            blocked_ids = {
                blocked_id if blocker_id == user_id else blocker_id
                for blocker_id, blocked_id in blocked_pairs
            }
        users = (
            {
                user.id: (user, profile)
                for user, profile in (
                    await self.session.execute(
                        select(User, UserProfile)
                        .outerjoin(UserProfile, UserProfile.user_id == User.id)
                        .where(User.id.in_(author_ids), User.state == AccountState.ACTIVE)
                    )
                ).all()
            }
            if author_ids
            else {}
        )
        server = (
            await self.session.get(CommunityServer, scope.channel.server_id)
            if scope.channel is not None
            else None
        )
        if scope.channel is not None:
            scope_name = scope.channel.name
        else:
            participant_names = [
                user.display_name
                for participant_id, (user, _profile) in users.items()
                if participant_id != user_id and participant_id not in blocked_ids
            ]
            scope_name = ", ".join(sorted(participant_names)) or "Direct conversation"
        scope_id = scope.channel_id if scope.channel_id is not None else scope.conversation_id
        if scope_id is None:
            raise RuntimeError("message pin scope is missing its identifier")
        results: list[PinnedMessageResult] = []
        for pin, message in rows:
            deleted = message.deleted_at is not None
            author_row = users.get(message.author_id) if message.author_id else None
            author = (
                UserResponse(
                    id=author_row[0].id,
                    username=author_row[0].username,
                    display_name=author_row[0].display_name,
                    avatar_storage_id=author_row[1].avatar_storage_id if author_row[1] else None,
                    created_at=author_row[0].created_at,
                )
                if not deleted and author_row is not None and message.author_id not in blocked_ids
                else None
            )
            results.append(
                PinnedMessageResult(
                    message_id=message.id,
                    scope_id=scope_id,
                    scope_kind="channel" if scope.channel is not None else "conversation",
                    scope_name=scope_name,
                    server_id=scope.channel.server_id if scope.channel is not None else None,
                    server_name=server.name if server is not None else None,
                    author_id=message.author_id if author is not None else None,
                    author=author,
                    created_at=message.created_at,
                    content=None if deleted else (message.content or "Attachment"),
                    deleted_at=message.deleted_at,
                    pinned_at=pin.pinned_at,
                )
            )
        return results

    @staticmethod
    def _event_data(
        message: Message,
        scope: MessageScope,
        *,
        is_pinned: bool,
        pinned_at: datetime | None,
    ) -> dict[str, str | bool | None]:
        return {
            "message_id": str(message.id),
            "scope_id": str(scope.channel_id or scope.conversation_id),
            "channel_id": str(scope.channel_id) if scope.channel_id else None,
            "direct_conversation_id": (
                str(scope.conversation_id) if scope.conversation_id else None
            ),
            "is_pinned": is_pinned,
            "pinned_at": pinned_at.isoformat() if pinned_at else None,
        }
