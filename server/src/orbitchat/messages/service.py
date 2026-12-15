from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from math import ceil
from typing import Literal
from uuid import UUID

from sqlalchemy import and_, exists, func, literal, or_, select, text, tuple_
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import highest_role_position
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.core.metrics import HttpMetrics
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import (
    AccountState,
    Channel,
    DirectConversation,
    DirectConversationParticipant,
    MembershipState,
    Message,
    MessageAttachment,
    MessagePin,
    MessageReaction,
    Permission,
    ReadState,
    ServerMember,
    StorageObject,
    UploadPurpose,
    UploadState,
    User,
    UserBlock,
    UserProfile,
    VoiceMessageMetadata,
)
from orbitchat.messages.schemas import (
    MessageCreate,
    MessageResponse,
    MessagesResponse,
    ReactionResponse,
    ReactionUserResponse,
    ReactionUsersResponse,
    ReadStateResponse,
    ReplyPreview,
    UnreadStateResponse,
)
from orbitchat.moderation.schemas import ModerationAction
from orbitchat.permissions.service import (
    PermissionContext,
    evaluate_permissions,
    users_with_permission,
)
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.uploads.schemas import (
    MessageAttachmentResponse,
    UploadScanStatus,
    VoiceMetadataResponse,
    upload_scan_status,
)
from orbitchat.users.schemas import UserResponse


@dataclass(frozen=True, slots=True)
class MessageScope:
    key: str
    channel: Channel | None
    conversation: DirectConversation | None
    recipients: frozenset[UUID]
    timeout_until: datetime | None = None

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


def member_timed_out(until: datetime) -> ApiError:
    return ApiError(
        403,
        "member_timed_out",
        "You are timed out in this server",
        {"timeout_until": until.isoformat()},
    )


type BudgetObservation = Literal["counted", "unmetered", "exceeded"]


class MessageService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def _account_budget(self, user_id: UUID) -> BudgetObservation | None:
        mode = self.settings.message_budget_mode
        if mode == "off":
            return None

        # The account window participates in the mutation commit. An already-running
        # mutation of the same account has priority; no request waits on its budget.
        # Row locks acquired by the caller never span a Redis round trip.
        limit = self.settings.message_budget_attempts
        row = (
            await self.session.execute(
                text("""
                    INSERT INTO message_budget_windows AS budget (user_id, reset_at, consumed)
                    SELECT :user_id, statement_timestamp() + (:seconds * interval '1 second'), 1
                    WHERE pg_try_advisory_xact_lock(hashtextextended(:lock_key, 0))
                    ON CONFLICT (user_id) DO UPDATE SET
                        reset_at = CASE WHEN budget.reset_at <= statement_timestamp()
                            THEN excluded.reset_at ELSE budget.reset_at END,
                        consumed = CASE WHEN budget.reset_at <= statement_timestamp()
                            THEN 1 ELSE LEAST(budget.consumed + 1, :limit + 1) END
                    RETURNING consumed,
                        extract(epoch FROM (reset_at - statement_timestamp())) AS retry_after
                """),
                {
                    "user_id": user_id,
                    "seconds": self.settings.message_budget_window_seconds,
                    "lock_key": f"message-budget:{user_id}",
                    "limit": limit,
                },
            )
        ).one_or_none()
        metrics = self.session.info.get("metrics")
        if row is None:
            if isinstance(metrics, HttpMetrics):
                metrics.increment("message_budget_unavailable_total")
            if mode == "enforce":
                raise ApiError(
                    503,
                    "message_budget_unavailable",
                    "Another message mutation is committing",
                    {"retry_after_seconds": 1},
                    headers={"Retry-After": "1"},
                )
            return "unmetered"
        consumed, remaining = row
        if consumed <= limit:
            return "counted" if mode == "observe" else None
        if isinstance(metrics, HttpMetrics):
            metrics.increment("message_budget_exceeded_total")
        if mode == "enforce":
            retry_after = max(1, ceil(remaining))
            raise ApiError(
                429,
                "message_budget_exceeded",
                "Wait before changing messages again",
                {"retry_after_seconds": retry_after},
                headers={"Retry-After": str(retry_after)},
            )
        return "exceeded"

    async def _commit_observed_mutation(self, observation: BudgetObservation | None) -> None:
        await self.session.commit()
        metrics = self.session.info.get("metrics")
        if observation is None or not isinstance(metrics, HttpMetrics):
            return
        metrics.increment("message_budget_observe_committed_total")
        if observation == "unmetered":
            metrics.increment("message_budget_observe_unmetered_commits_total")
        elif observation == "exceeded":
            metrics.increment("message_budget_observe_exceeded_commits_total")

    async def channel_scope(
        self,
        user_id: UUID,
        channel_id: UUID,
        *,
        interactive: bool,
        include_recipients: bool = True,
        fresh: bool = False,
    ) -> MessageScope:
        channel = await self.session.get(Channel, channel_id, populate_existing=fresh)
        if channel is None:
            raise ApiError(404, "channel_not_found", "Channel not found")
        permissions = await evaluate_permissions(
            self.session, server_id=channel.server_id, user_id=user_id, channel=channel, fresh=fresh
        )
        if not permissions.has(Permission.VIEW_CHANNEL):
            raise ApiError(404, "channel_not_found", "Channel not found")
        if interactive and not permissions.has(Permission.SEND_MESSAGES):
            if permissions.timeout_until is not None:
                raise member_timed_out(permissions.timeout_until)
            raise ApiError(403, "permission_denied", "Message permission denied")
        recipients: set[UUID] = (
            await users_with_permission(
                self.session,
                server_id=channel.server_id,
                channel=channel,
                permission=Permission.VIEW_CHANNEL,
                fresh=fresh,
            )
            if include_recipients
            else set()
        )
        return MessageScope(
            key=message_scope_key(channel_id=channel.id, conversation_id=None),
            channel=channel,
            conversation=None,
            recipients=frozenset(recipients),
            timeout_until=permissions.timeout_until,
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

    async def scope_for_message(
        self,
        user_id: UUID,
        message: Message,
        *,
        interactive: bool,
        include_recipients: bool = True,
    ) -> MessageScope:
        if message.channel_id is not None:
            return await self.channel_scope(
                user_id,
                message.channel_id,
                interactive=interactive,
                include_recipients=include_recipients,
            )
        if message.direct_conversation_id is not None:
            return await self.direct_scope(
                user_id, message.direct_conversation_id, interactive=interactive
            )
        raise ApiError(500, "message_scope_invalid", "Message scope is unavailable")

    async def _reaction_scope(
        self,
        user_id: UUID,
        message: Message,
        *,
        interactive: bool,
        include_recipients: bool = True,
    ) -> MessageScope:
        try:
            return await self.scope_for_message(
                user_id, message, interactive=interactive, include_recipients=include_recipients
            )
        except ApiError as error:
            if error.status_code == 404:
                # Do not reveal which private message scope existed.
                raise ApiError(404, "message_not_found", "Message not found") from None
            raise

    async def _reply_previews(self, messages: list[Message]) -> dict[UUID, ReplyPreview]:
        ids = {message.reply_to_id for message in messages if message.reply_to_id is not None}
        if not ids:
            return {}
        rows = (
            await self.session.execute(
                select(Message, User)
                .outerjoin(User, User.id == Message.author_id)
                .where(Message.id.in_(ids))
            )
        ).all()
        scopes = {message.id: message.scope_key for message in messages}
        targets = {target.id: (target, author) for target, author in rows}
        result: dict[UUID, ReplyPreview] = {}
        for message in messages:
            if message.reply_to_id is None:
                continue
            pair = targets.get(message.reply_to_id)
            if pair is None or pair[0].scope_key != scopes[message.id] or pair[0].deleted_at:
                result[message.id] = ReplyPreview(id=message.reply_to_id, unavailable=True)
            else:
                target, author = pair
                active = author is not None and author.state == AccountState.ACTIVE
                result[message.id] = ReplyPreview(
                    id=target.id,
                    author_id=author.id if active and author is not None else None,
                    author_name=author.display_name
                    if active and author is not None
                    else "Unavailable user",
                    excerpt=(target.content or "Attachment")[:160],
                )
        return result

    async def _response(self, message: Message) -> MessageResponse:
        return (await self._responses([message]))[0]

    async def _responses(self, messages: list[Message]) -> list[MessageResponse]:
        if not messages:
            return []
        ids = [message.id for message in messages if message.deleted_at is None]
        reactions: dict[UUID, list[MessageReaction]] = {}
        attachments: dict[UUID, list[MessageAttachment]] = {}
        attachment_scan_statuses: dict[UUID, UploadScanStatus] = {}
        voices: dict[UUID, VoiceMessageMetadata] = {}
        pinned_ids: set[UUID] = set()
        if ids:
            for reaction in (
                await self.session.scalars(
                    select(MessageReaction)
                    .where(MessageReaction.message_id.in_(ids))
                    .order_by(
                        MessageReaction.created_at, MessageReaction.user_id, MessageReaction.emoji
                    )
                )
            ).all():
                reactions.setdefault(reaction.message_id, []).append(reaction)
            for attachment, state, scan_result in (
                await self.session.execute(
                    select(MessageAttachment, StorageObject.state, StorageObject.scan_result)
                    .join(StorageObject, StorageObject.id == MessageAttachment.storage_object_id)
                    .where(MessageAttachment.message_id.in_(ids))
                    .order_by(MessageAttachment.position)
                )
            ).all():
                attachments.setdefault(attachment.message_id, []).append(attachment)
                attachment_scan_statuses[attachment.id] = upload_scan_status(state, scan_result)
            pinned_ids = set(
                (
                    await self.session.scalars(
                        select(MessagePin.message_id).where(MessagePin.message_id.in_(ids))
                    )
                ).all()
            )
            attachment_ids = [
                attachment.id for group in attachments.values() for attachment in group
            ]
            if attachment_ids:
                voices = {
                    voice.attachment_id: voice
                    for voice in (
                        await self.session.scalars(
                            select(VoiceMessageMetadata).where(
                                VoiceMessageMetadata.attachment_id.in_(attachment_ids)
                            )
                        )
                    ).all()
                }
        replies = await self._reply_previews(messages)
        result: list[MessageResponse] = []
        for message in messages:
            result.append(
                MessageResponse(
                    id=message.id,
                    author_id=message.author_id,
                    direct_conversation_id=message.direct_conversation_id,
                    channel_id=message.channel_id,
                    content=message.content,
                    reply_to_id=message.reply_to_id,
                    reply=replies.get(message.id),
                    reactions_revision=message.reactions_revision,
                    is_pinned=message.id in pinned_ids,
                    created_at=message.created_at,
                    edited_at=message.edited_at,
                    deleted_at=message.deleted_at,
                    idempotency_key=message.idempotency_key,
                    client_nonce=message.client_nonce,
                    reactions=[
                        ReactionResponse(
                            user_id=item.user_id, emoji=item.emoji, created_at=item.created_at
                        )
                        for item in reactions.get(message.id, [])
                    ],
                    attachments=[
                        self._attachment_response(
                            item, voices.get(item.id), attachment_scan_statuses[item.id]
                        )
                        for item in attachments.get(message.id, [])
                    ],
                )
            )
        return result

    async def _attach_uploads(
        self,
        owner_id: UUID,
        message: Message,
        scope: MessageScope,
        upload_ids: list[UUID],
    ) -> None:
        if not upload_ids:
            return
        rows = list(
            (
                await self.session.scalars(
                    select(StorageObject)
                    .where(StorageObject.id.in_(upload_ids))
                    .order_by(StorageObject.id)
                    .with_for_update()
                )
            ).all()
        )
        uploads = {upload.id: upload for upload in rows}
        if set(uploads) != set(upload_ids):
            raise ApiError(422, "attachment_unavailable", "Attachment is unavailable")
        already_attached = await self.session.scalar(
            select(MessageAttachment.storage_object_id).where(
                MessageAttachment.storage_object_id.in_(upload_ids)
            )
        )
        if already_attached is not None:
            raise ApiError(409, "attachment_in_use", "Attachment is already used by a message")
        ordered_uploads = [uploads[upload_id] for upload_id in upload_ids]
        if any(
            upload.owner_id != owner_id
            or upload.state is not UploadState.READY
            or upload.scope_key != scope.key
            for upload in ordered_uploads
        ):
            raise ApiError(422, "attachment_unavailable", "Attachment is unavailable")
        voice_uploads = [
            upload for upload in ordered_uploads if upload.purpose is UploadPurpose.VOICE_MESSAGE
        ]
        if voice_uploads and len(ordered_uploads) != 1:
            raise ApiError(
                422,
                "voice_attachment_exclusive",
                "A voice message must be the message's only attachment",
            )
        for position, upload in enumerate(ordered_uploads):
            if (
                upload.detected_content_type is None
                or upload.actual_size is None
                or upload.actual_checksum_sha256 is None
            ):
                raise ApiError(422, "attachment_unavailable", "Attachment is unavailable")
            attachment = MessageAttachment(
                id=uuid7(),
                message_id=message.id,
                storage_object_id=upload.id,
                file_name=upload.display_filename,
                content_type=upload.detected_content_type,
                size=upload.actual_size,
                checksum_sha256=upload.actual_checksum_sha256,
                position=position,
                image_width=upload.image_width,
                image_height=upload.image_height,
            )
            self.session.add(attachment)
            if upload.purpose is UploadPurpose.VOICE_MESSAGE:
                if upload.audio_duration_ms is None or upload.audio_codec is None:
                    raise ApiError(422, "attachment_unavailable", "Voice metadata is unavailable")
                self.session.add(
                    VoiceMessageMetadata(
                        attachment_id=attachment.id,
                        duration_ms=upload.audio_duration_ms,
                        codec=upload.audio_codec,
                        mime_type=upload.detected_content_type,
                        waveform=upload.waveform,
                    )
                )
        await self.session.flush()

    @staticmethod
    def _attachment_response(
        attachment: MessageAttachment,
        voice: VoiceMessageMetadata | None,
        scan_status: UploadScanStatus = "not_scanned",
    ) -> MessageAttachmentResponse:
        voice_response = None
        if voice is not None:
            voice_response = VoiceMetadataResponse(
                duration_ms=voice.duration_ms,
                codec=voice.codec,
                mime_type=voice.mime_type,
                waveform=voice.waveform,
            )
        return MessageAttachmentResponse(
            id=attachment.id,
            upload_id=attachment.storage_object_id,
            position=attachment.position,
            filename=attachment.file_name,
            content_type=attachment.content_type,
            size=attachment.size,
            checksum_sha256=attachment.checksum_sha256,
            scan_status=scan_status,
            image_width=attachment.image_width,
            image_height=attachment.image_height,
            voice=voice_response,
        )

    async def _validate_reply(self, scope: MessageScope, reply_to_id: UUID | None) -> None:
        if reply_to_id is None:
            return
        reply = await self.session.get(Message, reply_to_id)
        if reply is None or reply.scope_key != scope.key or reply.deleted_at is not None:
            raise ApiError(422, "invalid_reply_target", "Reply target is unavailable")

    async def _replay(self, existing: Message, payload: MessageCreate) -> MessageMutationResult:
        existing_attachment_ids = tuple(
            (
                await self.session.scalars(
                    select(MessageAttachment.storage_object_id)
                    .where(MessageAttachment.message_id == existing.id)
                    .order_by(MessageAttachment.position)
                )
            ).all()
        )
        if (
            existing.content != payload.content
            or existing.reply_to_id != payload.reply_to_id
            or existing.client_nonce != payload.client_nonce
            or existing_attachment_ids != tuple(payload.attachment_ids)
        ):
            raise ApiError(
                409,
                "idempotency_conflict",
                "Idempotency key was already used with different content",
            )
        return MessageMutationResult(message=await self._response(existing), created=False)

    async def create(
        self,
        context: AuthContext,
        scope: MessageScope,
        payload: MessageCreate,
        idempotency_key: str,
        request_id: str,
    ) -> MessageMutationResult:
        await self._validate_reply(scope, payload.reply_to_id)
        if scope.channel is not None:
            channel = await self.session.scalar(
                select(Channel)
                .where(Channel.id == scope.channel.id)
                # Concurrent sends share this lock; channel deletion/settings
                # changes still wait for the authorized transaction to finish.
                .with_for_update(read=True)
                .execution_options(populate_existing=True)
            )
            if channel is None:
                raise ApiError(404, "channel_not_found", "Channel not found")
            permissions = await evaluate_permissions(
                self.session, server_id=channel.server_id, user_id=context.user.id, channel=channel
            )
            if not permissions.has(Permission.VIEW_CHANNEL):
                raise ApiError(404, "channel_not_found", "Channel not found")
            if not permissions.has(Permission.SEND_MESSAGES):
                if permissions.timeout_until is not None:
                    raise member_timed_out(permissions.timeout_until)
                raise ApiError(403, "permission_denied", "Message permission denied")
            # The caller's snapshot can predate a committed override/kick/ban.
            # Refresh fanout inside the write; delivery also rechecks resources.
            scope = await self.channel_scope(
                context.user.id, channel.id, interactive=True, fresh=True
            )
            if channel.slowmode_seconds and not permissions.has(Permission.MANAGE_MESSAGES):
                # Only one author in one channel is serialized for slowmode.
                # Acquire before replay lookup and the database-clock read.
                await self.session.execute(
                    text("SELECT pg_advisory_xact_lock(hashtextextended(:key, 0))"),
                    {"key": f"slowmode:{channel.id}:{context.user.id}"},
                )
            existing = await self.session.scalar(
                select(Message).where(
                    Message.author_id == context.user.id,
                    Message.scope_key == scope.key,
                    Message.idempotency_key == idempotency_key,
                )
            )
            if existing is not None:
                return await self._replay(existing, payload)
            now = await self.session.scalar(select(func.clock_timestamp()))
            if now is None:  # pragma: no cover - database clock invariant
                raise RuntimeError("database clock unavailable")
            if channel.slowmode_seconds and not permissions.has(Permission.MANAGE_MESSAGES):
                last_message_at = await self.session.scalar(
                    select(Message.created_at)
                    .where(Message.channel_id == channel.id, Message.author_id == context.user.id)
                    .order_by(Message.created_at.desc(), Message.id.desc())
                    .limit(1)
                )
                if last_message_at is not None:
                    retry_at = last_message_at + timedelta(seconds=channel.slowmode_seconds)
                    if retry_at > now:
                        retry_after_seconds = ceil((retry_at - now).total_seconds())
                        raise ApiError(
                            429,
                            "channel_slowmode",
                            "Wait before sending another message",
                            {
                                "retry_after_seconds": retry_after_seconds,
                                "retry_at": retry_at.isoformat(),
                                "server_time": now.isoformat(),
                            },
                            headers={"Retry-After": str(retry_after_seconds)},
                        )
        else:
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
            return await self._replay(existing, payload)
        message = await self.session.get(Message, inserted_id)
        if message is None:  # pragma: no cover - returned by insert
            raise RuntimeError("message insert failed")
        await self._attach_uploads(context.user.id, message, scope, payload.attachment_ids)
        # Replays and rejected attachments return before reserving a slot.
        observation = await self._account_budget(context.user.id)
        response = await self._response(message)
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.created",
            occurred_at=now,
            data={"message": response.model_dump(mode="json")},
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
        await self._commit_observed_mutation(observation)
        return MessageMutationResult(message=response, created=True)

    async def get(self, user_id: UUID, message_id: UUID) -> MessageResponse:
        message = await self.session.get(Message, message_id)
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        await self.scope_for_message(user_id, message, interactive=False, include_recipients=False)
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
                tuple_(Message.created_at, Message.id)
                < tuple_(literal(after_time), literal(after_id))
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
            items=await self._responses(selected),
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
        scope = await self.scope_for_message(context.user.id, message, interactive=False)
        if message.author_id != context.user.id:
            raise ApiError(403, "message_edit_denied", "Only the author can edit this message")
        if scope.timeout_until is not None:
            raise member_timed_out(scope.timeout_until)
        if message.deleted_at is not None:
            raise ApiError(409, "message_deleted", "Deleted messages cannot be edited")
        observation = await self._account_budget(context.user.id)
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
        await self._commit_observed_mutation(observation)
        return await self._response(message)

    async def _ensure_author_moderatable(
        self, actor: PermissionContext, author_id: UUID | None
    ) -> None:
        if author_id is None:
            return
        if author_id == actor.server.owner_id:
            raise ApiError(403, "owner_protected", "The server owner cannot be moderated")
        if actor.server.owner_id == actor.member.user_id:
            return
        author_member = await self.session.scalar(
            select(ServerMember).where(
                ServerMember.server_id == actor.server.id,
                ServerMember.user_id == author_id,
                ServerMember.state == MembershipState.ACTIVE,
            )
        )
        if author_member is None:
            return
        if actor.highest_role_position <= await highest_role_position(
            self.session, author_member.id
        ):
            raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")

    async def delete(
        self,
        context: AuthContext,
        message_id: UUID,
        request_id: str,
        *,
        moderator_request: bool = False,
        reason: str | None = None,
    ) -> None:
        message = await self.session.scalar(
            select(Message).where(Message.id == message_id).with_for_update()
        )
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        if moderator_request:
            scope = await self._reaction_scope(context.user.id, message, interactive=False)
        else:
            scope = await self.scope_for_message(context.user.id, message, interactive=False)
        own = message.author_id == context.user.id
        if own and moderator_request:
            raise ApiError(
                422, "invalid_moderation_target", "Delete your own messages without moderation"
            )
        # direct_scope already verified the caller's membership. Only the two
        # participants in this DM can remove each other's messages.
        participant_delete = own or (
            not moderator_request
            and scope.conversation is not None
            and len(scope.recipients) == 2
            and message.author_id in scope.recipients
        )
        if not participant_delete:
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
            await self._ensure_author_moderatable(permissions, message.author_id)
        if message.deleted_at is not None:
            return
        observation = await self._account_budget(context.user.id) if participant_delete else None
        now = datetime.now(UTC)
        message.content = None
        message.deleted_at = now
        storage_objects = list(
            (
                await self.session.scalars(
                    select(StorageObject)
                    .join(
                        MessageAttachment,
                        MessageAttachment.storage_object_id == StorageObject.id,
                    )
                    .where(MessageAttachment.message_id == message.id)
                    .with_for_update()
                )
            ).all()
        )
        for storage_object in storage_objects:
            storage_object.state = UploadState.DELETED
            storage_object.deleted_at = None
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="message.deleted",
            occurred_at=now,
            data={"message_id": str(message.id), "deleted_at": now.isoformat()},
        )
        if participant_delete:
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
        else:
            channel = scope.channel
            if channel is None:  # pragma: no cover - rejected above
                raise RuntimeError("moderated message has no channel")
            # Only identifiers and counts: deleted content never enters the audit trail.
            metadata: dict[str, str | int] = {
                "scope": scope.key,
                "server_id": str(channel.server_id),
                "channel_id": str(channel.id),
                "attachment_count": len(storage_objects),
            }
            if message.author_id is not None:
                metadata["author_id"] = str(message.author_id)
            if reason is not None:
                metadata["reason"] = reason
            add_audit_event(
                self.session,
                action=ModerationAction.MESSAGE_DELETE.value,
                request_id=request_id,
                occurred_at=now,
                server_id=channel.server_id,
                actor_id=context.user.id,
                session_id=context.session.id,
                target_type="message",
                target_id=message.id,
                metadata_safe=metadata,
            )
        await self._commit_observed_mutation(observation)

    async def add_reaction(
        self,
        context: AuthContext,
        message_id: UUID,
        emoji: str,
        request_id: str,
    ) -> ReactionResponse:
        message = await self.session.scalar(
            select(Message).where(Message.id == message_id).with_for_update()
        )
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self._reaction_scope(context.user.id, message, interactive=True)
        if message.deleted_at is not None:
            raise ApiError(404, "message_not_found", "Message not found")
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
            observation = await self._account_budget(context.user.id)
            message.reactions_revision += 1
            await self.session.flush()
            snapshot = await self._response(message)
            await enqueue_events(
                self.session,
                recipient_user_ids=set(scope.recipients),
                event_type="reaction.added",
                occurred_at=now,
                data={
                    "message_id": str(message.id),
                    "user_id": str(context.user.id),
                    "emoji": emoji,
                    "message": snapshot.model_dump(mode="json"),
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
            await self._commit_observed_mutation(observation)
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
        message = await self.session.scalar(
            select(Message).where(Message.id == message_id).with_for_update()
        )
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        scope = await self._reaction_scope(context.user.id, message, interactive=True)
        if message.deleted_at is not None:
            raise ApiError(404, "message_not_found", "Message not found")
        reaction = await self.session.scalar(
            select(MessageReaction).where(
                MessageReaction.message_id == message_id,
                MessageReaction.user_id == context.user.id,
                MessageReaction.emoji == emoji,
            )
        )
        if reaction is None:
            raise ApiError(404, "reaction_not_found", "Reaction not found")
        observation = await self._account_budget(context.user.id)
        await self.session.delete(reaction)
        message.reactions_revision += 1
        await self.session.flush()
        snapshot = await self._response(message)
        now = datetime.now(UTC)
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="reaction.removed",
            occurred_at=now,
            data={
                "message_id": str(message.id),
                "user_id": str(context.user.id),
                "emoji": emoji,
                "message": snapshot.model_dump(mode="json"),
            },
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
        await self._commit_observed_mutation(observation)

    async def reaction_users(
        self, user_id: UUID, message_id: UUID, emoji: str, limit: int, cursor: str | None
    ) -> ReactionUsersResponse:
        message = await self.session.get(Message, message_id)
        if message is None:
            raise ApiError(404, "message_not_found", "Message not found")
        await self._reaction_scope(user_id, message, interactive=False, include_recipients=False)
        if message.deleted_at is not None:
            raise ApiError(404, "message_not_found", "Message not found")
        after = None
        if cursor:
            payload = decode_cursor(cursor, self.settings)
            try:
                if payload["message"] != str(message_id) or payload["emoji"] != emoji:
                    raise ValueError("wrong reaction cursor")
                after = UUID(payload["user"])
            except (KeyError, ValueError) as exc:
                raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
        blocked = exists().where(
            or_(
                and_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == User.id),
                and_(UserBlock.blocked_id == user_id, UserBlock.blocker_id == User.id),
            )
        )
        statement = (
            select(MessageReaction, User, UserProfile)
            .select_from(MessageReaction)
            .outerjoin(
                User,
                and_(
                    User.id == MessageReaction.user_id, User.state == AccountState.ACTIVE, ~blocked
                ),
            )
            .outerjoin(UserProfile, UserProfile.user_id == User.id)
            .where(MessageReaction.message_id == message_id, MessageReaction.emoji == emoji)
        )
        if after is not None:
            statement = statement.where(MessageReaction.user_id > after)
        rows = (
            await self.session.execute(statement.order_by(MessageReaction.user_id).limit(limit + 1))
        ).all()
        selected = rows[:limit]
        return ReactionUsersResponse(
            items=[
                ReactionUserResponse(
                    user_id=reaction.user_id,
                    user=(
                        UserResponse(
                            id=user.id,
                            username=user.username,
                            display_name=user.display_name,
                            avatar_storage_id=profile.avatar_storage_id if profile else None,
                            created_at=user.created_at,
                        )
                        if user
                        else None
                    ),
                )
                for reaction, user, profile in selected
            ],
            next_cursor=encode_cursor(
                {"message": str(message_id), "emoji": emoji, "user": str(selected[-1][0].user_id)},
                self.settings,
            )
            if len(rows) > limit and selected
            else None,
        )

    async def unread_state(self, user_id: UUID, scope: MessageScope) -> UnreadStateResponse:
        marker = await self.session.scalar(
            select(ReadState).where(ReadState.user_id == user_id, ReadState.scope_key == scope.key)
        )
        query = select(func.count(Message.id)).where(
            Message.scope_key == scope.key,
            Message.deleted_at.is_(None),
            or_(Message.author_id != user_id, Message.author_id.is_(None)),
        )
        target = (
            await self.session.get(Message, marker.last_read_message_id)
            if marker and marker.last_read_message_id
            else None
        )
        if target is not None:
            query = query.where(
                or_(
                    Message.created_at > target.created_at,
                    and_(Message.created_at == target.created_at, Message.id > target.id),
                )
            )
        elif marker is not None:
            query = query.where(Message.created_at > marker.last_read_at)
        return UnreadStateResponse(
            unread_count=await self.session.scalar(query) or 0,
            last_read_message_id=marker.last_read_message_id if marker else None,
        )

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
        now = datetime.now(UTC)
        inserted = await self.session.scalar(
            insert(ReadState)
            .values(
                id=uuid7(),
                user_id=context.user.id,
                direct_conversation_id=scope.conversation_id,
                channel_id=scope.channel_id,
                scope_key=scope.key,
                last_read_message_id=target.id,
                last_read_at=now,
            )
            .on_conflict_do_nothing(constraint="uq_read_states_user_scope")
            .returning(ReadState.id)
        )
        read_state = await self.session.scalar(
            select(ReadState)
            .where(ReadState.user_id == context.user.id, ReadState.scope_key == scope.key)
            .with_for_update()
            .execution_options(populate_existing=True)
        )
        if read_state is None:
            raise RuntimeError("read-state upsert failed")  # pragma: no cover
        if inserted is None and read_state.last_read_message_id is not None:
            current = await self.session.get(Message, read_state.last_read_message_id)
            if current is not None and (current.created_at, current.id.int) >= (
                target.created_at,
                target.id.int,
            ):
                return self._read_response(read_state)
            read_state.last_read_message_id = target.id
            read_state.last_read_at = now
        elif inserted is None:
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
                "created_at": target.created_at.isoformat(),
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
