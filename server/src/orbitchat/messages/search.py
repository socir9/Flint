from __future__ import annotations

import hashlib
import re
from dataclasses import dataclass
from datetime import datetime
from typing import Literal
from uuid import UUID

from sqlalchemy import and_, exists, func, or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import (
    AccountState,
    Channel,
    ChannelPermissionOverride,
    ChannelType,
    CommunityServer,
    DirectConversationParticipant,
    MembershipState,
    Message,
    MessageAttachment,
    Permission,
    ServerMember,
    User,
    UserBlock,
    UserProfile,
)
from orbitchat.messages.schemas import (
    MessageSearchAttachmentSummary,
    MessageSearchResponse,
    MessageSearchResult,
)
from orbitchat.messages.service import message_scope_key
from orbitchat.permissions.service import (
    PermissionContext,
    channel_permissions,
    evaluate_permissions,
)
from orbitchat.uploads.validation import sanitize_filename
from orbitchat.users.schemas import UserResponse

EXCERPT_LENGTH = 200
MAX_SEARCH_ATTACHMENT_SUMMARIES = 3


@dataclass(frozen=True, slots=True)
class SearchFilters:
    query: str | None = None
    author_id: UUID | None = None
    channel_id: UUID | None = None
    conversation_id: UUID | None = None
    has_attachments: bool = False
    after: datetime | None = None
    before: datetime | None = None

    def fingerprint(self) -> str:
        parts = [
            self.query or "",
            str(self.author_id or ""),
            str(self.channel_id or ""),
            str(self.conversation_id or ""),
            "1" if self.has_attachments else "0",
            self.after.isoformat() if self.after else "",
            self.before.isoformat() if self.before else "",
        ]
        return hashlib.sha256("\x1f".join(parts).encode("utf-8")).hexdigest()[:32]


@dataclass(frozen=True, slots=True)
class SearchScope:
    key: str
    channel_id: UUID | None
    conversation_id: UUID | None
    server_id: UUID | None
    server_name: str | None
    name: str


def _escape_like(value: str) -> str:
    return value.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_")


def excerpt(content: str | None, query: str | None) -> str:
    if not content:
        return "Attachment"
    if len(content) <= EXCERPT_LENGTH:
        return content
    match = re.search(re.escape(query), content, re.IGNORECASE) if query else None
    start = max(0, match.start() - EXCERPT_LENGTH // 4) if match else 0
    end = min(len(content), start + EXCERPT_LENGTH - 2)
    start = max(0, end - (EXCERPT_LENGTH - 2))
    return ("…" if start else "") + content[start:end] + ("…" if end < len(content) else "")


def _attachment_kind(content_type: str) -> Literal["image", "audio", "video", "file"]:
    if content_type.startswith("image/"):
        return "image"
    if content_type.startswith("audio/"):
        return "audio"
    if content_type.startswith("video/"):
        return "video"
    return "file"


class MessageSearchService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def _accessible_scopes(self, user_id: UUID) -> dict[str, SearchScope]:
        scopes: dict[str, SearchScope] = {}
        conversation_ids = list(
            (
                await self.session.scalars(
                    select(DirectConversationParticipant.conversation_id).where(
                        DirectConversationParticipant.user_id == user_id
                    )
                )
            ).all()
        )
        if conversation_ids:
            names: dict[UUID, list[str]] = {item: [] for item in conversation_ids}
            for conversation_id, display_name in (
                await self.session.execute(
                    select(DirectConversationParticipant.conversation_id, User.display_name)
                    .join(User, User.id == DirectConversationParticipant.user_id)
                    .where(
                        DirectConversationParticipant.conversation_id.in_(conversation_ids),
                        DirectConversationParticipant.user_id != user_id,
                    )
                    .order_by(User.display_name)
                )
            ).all():
                names[conversation_id].append(display_name)
            for conversation_id, participants in names.items():
                key = message_scope_key(channel_id=None, conversation_id=conversation_id)
                scopes[key] = SearchScope(
                    key=key,
                    channel_id=None,
                    conversation_id=conversation_id,
                    server_id=None,
                    server_name=None,
                    name=", ".join(participants) or "Direct conversation",
                )
        server_ids = list(
            (
                await self.session.scalars(
                    select(ServerMember.server_id).where(
                        ServerMember.user_id == user_id,
                        ServerMember.state == MembershipState.ACTIVE,
                    )
                )
            ).all()
        )
        if not server_ids:
            return scopes
        channels = list(
            (
                await self.session.scalars(
                    select(Channel).where(
                        Channel.server_id.in_(server_ids), Channel.type != ChannelType.CATEGORY
                    )
                )
            ).all()
        )
        overrides: dict[UUID, list[ChannelPermissionOverride]] = {}
        if channels:
            for override in (
                await self.session.scalars(
                    select(ChannelPermissionOverride).where(
                        ChannelPermissionOverride.channel_id.in_([item.id for item in channels])
                    )
                )
            ).all():
                overrides.setdefault(override.channel_id, []).append(override)
        servers = {
            server.id: server
            for server in (
                await self.session.scalars(
                    select(CommunityServer).where(CommunityServer.id.in_(server_ids))
                )
            ).all()
        }
        contexts: dict[UUID, PermissionContext] = {}
        for server_id in server_ids:
            try:
                contexts[server_id] = await evaluate_permissions(
                    self.session, server_id=server_id, user_id=user_id
                )
            except ApiError:
                continue
        for channel in channels:
            context = contexts.get(channel.server_id)
            if context is None:
                continue
            allowed = channel_permissions(context, channel, overrides.get(channel.id, []))
            if not allowed & int(Permission.VIEW_CHANNEL):
                continue
            key = message_scope_key(channel_id=channel.id, conversation_id=None)
            scopes[key] = SearchScope(
                key=key,
                channel_id=channel.id,
                conversation_id=None,
                server_id=channel.server_id,
                server_name=servers[channel.server_id].name,
                name=channel.name,
            )
        return scopes

    def _decode(self, cursor: str, filters: SearchFilters) -> tuple[datetime, UUID]:
        payload = decode_cursor(cursor, self.settings)
        try:
            if payload["f"] != filters.fingerprint():
                raise ValueError("cursor belongs to different filters")
            after_time = datetime.fromisoformat(payload["created_at"])
            if after_time.tzinfo is None:
                raise ValueError("cursor time must include a timezone")
            return after_time, UUID(payload["id"])
        except (KeyError, ValueError) as exc:
            raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc

    async def search(
        self, user_id: UUID, filters: SearchFilters, *, limit: int, cursor: str | None
    ) -> MessageSearchResponse:
        if filters.channel_id is not None and filters.conversation_id is not None:
            raise ApiError(
                422, "search_scope_conflict", "Choose a channel or a conversation, not both"
            )
        if filters.after and filters.before and filters.after >= filters.before:
            raise ApiError(422, "search_range_invalid", "The start must be before the end")
        if not any(
            (
                filters.query,
                filters.author_id,
                filters.channel_id,
                filters.conversation_id,
                filters.has_attachments,
                filters.after,
                filters.before,
            )
        ):
            raise ApiError(422, "search_filter_required", "Enter text or choose a filter")
        position = self._decode(cursor, filters) if cursor else None
        scopes = await self._accessible_scopes(user_id)
        if filters.channel_id is not None:
            key = message_scope_key(channel_id=filters.channel_id, conversation_id=None)
            if key not in scopes:
                raise ApiError(404, "channel_not_found", "Channel not found")
            scopes = {key: scopes[key]}
        elif filters.conversation_id is not None:
            key = message_scope_key(channel_id=None, conversation_id=filters.conversation_id)
            if key not in scopes:
                raise ApiError(404, "conversation_not_found", "Conversation not found")
            scopes = {key: scopes[key]}
        if not scopes:
            return MessageSearchResponse(items=[], next_cursor=None)
        statement = select(Message).where(
            Message.scope_key.in_(list(scopes)), Message.deleted_at.is_(None)
        )
        if filters.query:
            statement = statement.where(
                Message.content.ilike(f"%{_escape_like(filters.query)}%", escape="\\")
            )
        if filters.author_id is not None:
            statement = statement.where(Message.author_id == filters.author_id)
        if filters.has_attachments:
            statement = statement.where(exists().where(MessageAttachment.message_id == Message.id))
        if filters.after is not None:
            statement = statement.where(Message.created_at >= filters.after)
        if filters.before is not None:
            statement = statement.where(Message.created_at < filters.before)
        if position is not None:
            statement = statement.where(
                or_(
                    Message.created_at < position[0],
                    and_(Message.created_at == position[0], Message.id < position[1]),
                )
            )
        rows = list(
            (
                await self.session.scalars(
                    statement.order_by(Message.created_at.desc(), Message.id.desc()).limit(
                        limit + 1
                    )
                )
            ).all()
        )
        selected = rows[:limit]
        return MessageSearchResponse(
            items=await self._results(user_id, selected, scopes, filters.query),
            next_cursor=encode_cursor(
                {
                    "f": filters.fingerprint(),
                    "created_at": selected[-1].created_at.isoformat(),
                    "id": str(selected[-1].id),
                },
                self.settings,
            )
            if len(rows) > limit and selected
            else None,
        )

    async def _results(
        self,
        user_id: UUID,
        messages: list[Message],
        scopes: dict[str, SearchScope],
        query: str | None,
    ) -> list[MessageSearchResult]:
        if not messages:
            return []
        author_ids = {message.author_id for message in messages if message.author_id}
        blocked = exists().where(
            or_(
                and_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == User.id),
                and_(UserBlock.blocked_id == user_id, UserBlock.blocker_id == User.id),
            )
        )
        authors = {
            user.id: UserResponse(
                id=user.id,
                username=user.username,
                display_name=user.display_name,
                avatar_storage_id=profile.avatar_storage_id if profile else None,
                created_at=user.created_at,
            )
            for user, profile in (
                await self.session.execute(
                    select(User, UserProfile)
                    .outerjoin(UserProfile, UserProfile.user_id == User.id)
                    .where(User.id.in_(author_ids), User.state == AccountState.ACTIVE, ~blocked)
                )
            ).all()
        }
        attachment_counts: dict[UUID, int] = {
            message_id: count
            for message_id, count in (
                await self.session.execute(
                    select(MessageAttachment.message_id, func.count())
                    .where(MessageAttachment.message_id.in_([item.id for item in messages]))
                    .group_by(MessageAttachment.message_id)
                )
            ).all()
        }
        attachment_summaries: dict[UUID, list[MessageSearchAttachmentSummary]] = {}
        attachment_rows = (
            await self.session.execute(
                select(
                    MessageAttachment.message_id,
                    MessageAttachment.file_name,
                    MessageAttachment.content_type,
                )
                .where(MessageAttachment.message_id.in_([item.id for item in messages]))
                .order_by(MessageAttachment.message_id, MessageAttachment.position)
            )
        ).all()
        for message_id, filename, content_type in attachment_rows:
            summaries = attachment_summaries.setdefault(message_id, [])
            if len(summaries) < MAX_SEARCH_ATTACHMENT_SUMMARIES:
                summaries.append(
                    MessageSearchAttachmentSummary(
                        filename=sanitize_filename(filename), kind=_attachment_kind(content_type)
                    )
                )
        results: list[MessageSearchResult] = []
        for message in messages:
            scope = scopes[message.scope_key]
            results.append(
                MessageSearchResult(
                    message_id=message.id,
                    channel_id=scope.channel_id,
                    direct_conversation_id=scope.conversation_id,
                    server_id=scope.server_id,
                    server_name=scope.server_name,
                    scope_name=scope.name,
                    author_id=message.author_id,
                    author=authors.get(message.author_id) if message.author_id else None,
                    created_at=message.created_at,
                    edited_at=message.edited_at,
                    excerpt=excerpt(message.content, query),
                    attachment_count=attachment_counts.get(message.id, 0),
                    attachment_summaries=attachment_summaries.get(message.id, []),
                )
            )
        return results
