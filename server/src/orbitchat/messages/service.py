from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import and_, or_, select
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import (
    Channel,
    DirectConversation,
    DirectConversationParticipant,
    Message,
    MessageReaction,
    Permission,
    ReadState,
    User,
    UserBlock,
)
from orbitchat.messages.schemas import (
    MessageCreate,
    MessageResponse,
    MessagesResponse,
    ReactionResponse,
    ReadStateResponse,
)
from orbitchat.permissions.service import evaluate_permissions, users_with_permission
from orbitchat.realtime.outbox import enqueue_events


@dataclass(frozen=True, slots=True)
class MessageScope:
    key: str
    channel: Channel | None
    conversation: DirectConversation | None
    recipients: frozenset[UUID]

    @property
    def channel_id(self) -> UUID | None:
        return self.channel.id if self.channel is not None else None

    @property
    def conversation_id(self) -> UUID | None:
        return self.conversation.id if self.conversation is not None else None


@dataclass(frozen=True, slots=True)
class MessageMutationResult:
    message: MessageResponse
    created: bool


def message_scope_key(*, channel_id: UUID | None, conversation_id: UUID | None) -> str:
    if (channel_id is None) == (conversation_id is None):
        raise ValueError("exactly one message scope is required")
    return f"c:{channel_id}" if channel_id is not None else f"d:{conversation_id}"


class MessageService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def channel_scope(
        self, user_id: UUID, channel_id: UUID, *, interactive: bool
    ) -> MessageScope:
        channel = await self.session.get(Channel, channel_id)
        if channel is None:
            raise ApiError(404, "channel_not_found", "Channel not found")
        permissions = await evaluate_permissions(
            self.session, server_id=channel.server_id, user_id=user_id, channel=channel
        )
        required = Permission.SEND_MESSAGES if interactive else Permission.VIEW_CHANNEL
        if not permissions.has(required):
            if required is Permission.VIEW_CHANNEL:
                raise ApiError(404, "channel_not_found", "Channel not found")
            raise ApiError(403, "permission_denied", "Message permission denied")
        recipients = await users_with_permission(
            self.session,
            server_id=channel.server_id,
            channel=channel,
            permission=Permission.VIEW_CHANNEL,
        )
        return MessageScope(
            key=message_scope_key(channel_id=channel.id, conversation_id=None),
            channel=channel,
            conversation=None,
            recipients=frozenset(recipients),
        )

    async def direct_scope(
        self, user_id: UUID, conversation_id: UUID, *, interactive: bool
    ) -> MessageScope:
        conversation = await self.session.get(DirectConversation, conversation_id)
        if conversation is None:
            raise ApiError(404, "conversation_not_found", "Conversation not found")
        participant_ids = set(
            (
                await self.session.scalars(
                    select(DirectConversationParticipant.user_id).where(
                        DirectConversationParticipant.conversation_id == conversation_id
                    )
                )
            ).all()
        )
        if user_id not in participant_ids:
            raise ApiError(404, "conversation_not_found", "Conversation not found")
        if interactive:
            await self.session.scalars(
                select(User).where(User.id.in_(participant_ids)).order_by(User.id).with_for_update()
            )
            blocked = await self.session.scalar(
                select(UserBlock.blocker_id).where(
                    UserBlock.blocker_id.in_(participant_ids),
                    UserBlock.blocked_id.in_(participant_ids),
                )
            )
            if blocked is not None:
                raise ApiError(403, "relationship_blocked", "Direct interaction is blocked")
        return MessageScope(
            key=message_scope_key(channel_id=None, conversation_id=conversation.id),
            channel=None,
            conversation=conversation,
            recipients=frozenset(participant_ids),
        )

    async def _scope_for_message(
        self, user_id: UUID, message: Message, *, interactive: bool
    ) -> MessageScope:
        if message.channel_id is not None:
            return await self.channel_scope(user_id, message.channel_id, interactive=interactive)
        if message.direct_conversation_id is not None:
            return await self.direct_scope(
                user_id, message.direct_conversation_id, interactive=interactive
            )
        raise ApiError(500, "message_scope_invalid", "Message scope is unavailable")

    async def _response(self, message: Message) -> MessageResponse:
        reactions = list(
            (
                await self.session.scalars(
                    select(MessageReaction)
                    .where(MessageReaction.message_id == message.id)
                    .order_by(
                        MessageReaction.created_at,
                        MessageReaction.user_id,
                        MessageReaction.emoji,
                    )
                )
            ).all()
        )
        return MessageResponse(
            id=message.id,
            author_id=message.author_id,
            direct_conversation_id=message.direct_conversation_id,
            channel_id=message.channel_id,
            content=message.content,
            reply_to_id=message.reply_to_id,
            created_at=message.created_at,
            edited_at=message.edited_at,
            deleted_at=message.deleted_at,
            idempotency_key=message.idempotency_key,
            client_nonce=message.client_nonce,
            reactions=[
                ReactionResponse(
                    user_id=reaction.user_id,
                    emoji=reaction.emoji,
                    created_at=reaction.created_at,
                )
                for reaction in reactions
            ],
        )

    async def _validate_reply(self, scope: MessageScope, reply_to_id: UUID | None) -> None:
        if reply_to_id is None:
            return
        reply = await self.session.get(Message, reply_to_id)
        if reply is None or reply.scope_key != scope.key or reply.deleted_at is not None:
            raise ApiError(422, "invalid_reply_target", "Reply target is unavailable")

    async def create(
        self,
        context: AuthContext,
        scope: MessageScope,
        payload: MessageCreate,
        idempotency_key: str,
        request_id: str,
    ) -> MessageMutationResult:
        await self._validate_reply(scope, payload.reply_to_id)
        now = datetime.now(UTC)
        message_id = uuid7()
        inserted_id = await self.session.scalar(
            insert(Message)
            .values(
                id=message_id,
                author_id=context.user.id,
                direct_conversation_id=scope.conversation_id,
                channel_id=scope.channel_id,
                scope_key=scope.key,
                content=payload.content,
                reply_to_id=payload.reply_to_id,
                created_at=now,
                edited_at=None,
                deleted_at=None,
                idempotency_key=idempotency_key,
                client_nonce=payload.client_nonce,
            )
            .on_conflict_do_nothing(constraint="uq_messages_author_scope_idempotency")
            .returning(Message.id)
        )
        if inserted_id is None:
            existing = await self.session.scalar(
                select(Message).where(
                    Message.author_id == context.user.id,
                    Message.scope_key == scope.key,
                    Message.idempotency_key == idempotency_key,
                )
            )
            if existing is None:  # pragma: no cover - unique index invariant
                raise RuntimeError("idempotent message lookup failed")
            if (
                existing.content != payload.content
                or existing.reply_to_id != payload.reply_to_id
                or existing.client_nonce != payload.client_nonce
            ):
                raise ApiError(
                    409,
                    "idempotency_conflict",
                    "Idempotency key was already used with different content",
                )
            return MessageMutationResult(message=await self._response(existing), created=False)
        message = await self.session.get(Message, inserted_id)
        if message is None:  # pragma: no cover - returned by insert
            raise RuntimeError("message insert failed")
        event_data = {
            "message": {
                "id": str(message.id),
                "author_id": str(context.user.id),
                "direct_conversation_id": (
                    str(scope.conversation_id) if scope.conversation_id is not None else None
                ),
                "channel_id": str(scope.channel_id) if scope.channel_id is not None else None,
                "content": message.content,
                "reply_to_id": str(message.reply_to_id)
                if message.reply_to_id is not None
                else None,
                "created_at": now.isoformat(),
                "client_nonce": message.client_nonce,
            }
        }
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.created",
            occurred_at=now,
            data=event_data,
        )
        add_audit_event(
            self.session,
            action="message.created",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="message",
            target_id=message.id,
            metadata_safe={"scope": scope.key},
        )
        if scope.conversation is not None:
            scope.conversation.last_activity_at = now
        await self.session.commit()
        return MessageMutationResult(message=await self._response(message), created=True)

    async def get(self, user_id: UUID, message_id: UUID) -> MessageResponse:
        message = await self.session.get(Message, message_id)
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        await self._scope_for_message(user_id, message, interactive=False)
        return await self._response(message)

    async def list(
        self,
        scope: MessageScope,
        *,
        limit: int,
        cursor: str | None,
    ) -> MessagesResponse:
        after_time: datetime | None = None
        after_id: UUID | None = None
        if cursor is not None:
            payload = decode_cursor(cursor, self.settings)
            try:
                after_time = datetime.fromisoformat(payload["created_at"])
                after_id = UUID(payload["id"])
                if after_time.tzinfo is None:
                    raise ValueError("cursor time must include a timezone")
            except (KeyError, ValueError) as exc:
                raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
        statement = select(Message).where(Message.scope_key == scope.key)
        if after_time is not None and after_id is not None:
            statement = statement.where(
                or_(
                    Message.created_at < after_time,
                    and_(Message.created_at == after_time, Message.id < after_id),
                )
            )
        messages = list(
            (
                await self.session.scalars(
                    statement.order_by(Message.created_at.desc(), Message.id.desc()).limit(
                        limit + 1
                    )
                )
            ).all()
        )
        selected = messages[:limit]
        next_cursor = None
        if len(messages) > limit and selected:
            last = selected[-1]
            next_cursor = encode_cursor(
                {"created_at": last.created_at.isoformat(), "id": str(last.id)}, self.settings
            )
        return MessagesResponse(
            items=[await self._response(message) for message in selected],
            next_cursor=next_cursor,
        )

    async def update(
        self,
        context: AuthContext,
        message_id: UUID,
        content: str,
        request_id: str,
    ) -> MessageResponse:
        message = await self.session.scalar(
            select(Message).where(Message.id == message_id).with_for_update()
        )
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self._scope_for_message(context.user.id, message, interactive=False)
        if message.author_id != context.user.id:
            raise ApiError(403, "message_edit_denied", "Only the author can edit this message")
        if message.deleted_at is not None:
            raise ApiError(409, "message_deleted", "Deleted messages cannot be edited")
        now = datetime.now(UTC)
        message.content = content
        message.edited_at = now
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.updated",
            occurred_at=now,
            data={"message_id": str(message.id), "content": content, "edited_at": now.isoformat()},
        )
        add_audit_event(
            self.session,
            action="message.updated",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="message",
            target_id=message.id,
        )
        await self.session.commit()
        return await self._response(message)

    async def delete(self, context: AuthContext, message_id: UUID, request_id: str) -> None:
        message = await self.session.scalar(
            select(Message).where(Message.id == message_id).with_for_update()
        )
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self._scope_for_message(context.user.id, message, interactive=False)
        if message.author_id != context.user.id:
            if scope.channel is None:
                raise ApiError(403, "message_delete_denied", "Cannot delete this message")
            permissions = await evaluate_permissions(
                self.session,
                server_id=scope.channel.server_id,
                user_id=context.user.id,
                channel=scope.channel,
            )
            if not permissions.has(Permission.MANAGE_MESSAGES):
                raise ApiError(403, "message_delete_denied", "Cannot delete this message")
        if message.deleted_at is not None:
            return
        now = datetime.now(UTC)
        message.content = None
        message.deleted_at = now
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.deleted",
            occurred_at=now,
            data={"message_id": str(message.id), "deleted_at": now.isoformat()},
        )
        add_audit_event(
            self.session,
            action="message.deleted",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="message",
            target_id=message.id,
        )
        await self.session.commit()

    async def add_reaction(
        self,
        context: AuthContext,
        message_id: UUID,
        emoji: str,
        request_id: str,
    ) -> ReactionResponse:
        message = await self.session.get(Message, message_id)
        if message is None or message.deleted_at is not None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self._scope_for_message(context.user.id, message, interactive=True)
        now = datetime.now(UTC)
        inserted = await self.session.scalar(
            insert(MessageReaction)
            .values(message_id=message.id, user_id=context.user.id, emoji=emoji, created_at=now)
            .on_conflict_do_nothing(
                index_elements=[
                    MessageReaction.message_id,
                    MessageReaction.user_id,
                    MessageReaction.emoji,
                ]
            )
            .returning(MessageReaction.created_at)
        )
        if inserted is not None:
            await enqueue_events(
                self.session,
                recipient_user_ids=set(scope.recipients),
                event_type="reaction.added",
                occurred_at=now,
                data={
                    "message_id": str(message.id),
                    "user_id": str(context.user.id),
                    "emoji": emoji,
                },
            )
            add_audit_event(
                self.session,
                action="reaction.added",
                request_id=request_id,
                occurred_at=now,
                actor_id=context.user.id,
                session_id=context.session.id,
                target_type="message",
                target_id=message.id,
                metadata_safe={"emoji": emoji},
            )
            await self.session.commit()
        reaction_time = inserted or await self.session.scalar(
            select(MessageReaction.created_at).where(
                MessageReaction.message_id == message.id,
                MessageReaction.user_id == context.user.id,
                MessageReaction.emoji == emoji,
            )
        )
        if reaction_time is None:  # pragma: no cover - upsert invariant
            raise RuntimeError("reaction upsert failed")
        return ReactionResponse(user_id=context.user.id, emoji=emoji, created_at=reaction_time)

    async def remove_reaction(
        self,
        context: AuthContext,
        message_id: UUID,
        emoji: str,
        request_id: str,
    ) -> None:
        reaction = await self.session.scalar(
            select(MessageReaction)
            .where(
                MessageReaction.message_id == message_id,
                MessageReaction.user_id == context.user.id,
                MessageReaction.emoji == emoji,
            )
            .with_for_update()
        )
        if reaction is None:
            raise ApiError(404, "reaction_not_found", "Reaction not found")
        message = await self.session.get(Message, message_id)
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self._scope_for_message(context.user.id, message, interactive=True)
        await self.session.delete(reaction)
        now = datetime.now(UTC)
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="reaction.removed",
            occurred_at=now,
            data={"message_id": str(message.id), "user_id": str(context.user.id), "emoji": emoji},
        )
        add_audit_event(
            self.session,
            action="reaction.removed",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="message",
            target_id=message.id,
            metadata_safe={"emoji": emoji},
        )
        await self.session.commit()

    async def update_read_state(
        self,
        context: AuthContext,
        scope: MessageScope,
        last_read_message_id: UUID,
        request_id: str,
    ) -> ReadStateResponse:
        target = await self.session.get(Message, last_read_message_id)
        if target is None or target.scope_key != scope.key:
            raise ApiError(422, "invalid_read_state", "Read-state message is outside this scope")
        read_state = await self.session.scalar(
            select(ReadState)
            .where(ReadState.user_id == context.user.id, ReadState.scope_key == scope.key)
            .with_for_update()
        )
        now = datetime.now(UTC)
        if read_state is None:
            read_state = ReadState(
                user_id=context.user.id,
                direct_conversation_id=scope.conversation_id,
                channel_id=scope.channel_id,
                scope_key=scope.key,
                last_read_message_id=target.id,
                last_read_at=now,
            )
            self.session.add(read_state)
            await self.session.flush()
        elif read_state.last_read_message_id is not None:
            current = await self.session.get(Message, read_state.last_read_message_id)
            if current is not None and (current.created_at, current.id.int) >= (
                target.created_at,
                target.id.int,
            ):
                return self._read_response(read_state)
            read_state.last_read_message_id = target.id
            read_state.last_read_at = now
        else:
            read_state.last_read_message_id = target.id
            read_state.last_read_at = now
        recipients = set(scope.recipients) if scope.conversation is not None else {context.user.id}
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="read_state.updated",
            occurred_at=now,
            data={
                "user_id": str(context.user.id),
                "scope": scope.key,
                "last_read_message_id": str(target.id),
                "last_read_at": now.isoformat(),
            },
        )
        add_audit_event(
            self.session,
            action="read_state.updated",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="message",
            target_id=target.id,
            metadata_safe={"scope": scope.key},
        )
        await self.session.commit()
        return self._read_response(read_state)

    @staticmethod
    def _read_response(read_state: ReadState) -> ReadStateResponse:
        return ReadStateResponse(
            id=read_state.id,
            user_id=read_state.user_id,
            direct_conversation_id=read_state.direct_conversation_id,
            channel_id=read_state.channel_id,
            last_read_message_id=read_state.last_read_message_id,
            last_read_at=read_state.last_read_at,
        )
