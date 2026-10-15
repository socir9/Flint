from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import delete, func, select, update
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import channel_response
from orbitchat.communities.schemas import (
    ChannelCreate,
    ChannelResponse,
    ChannelUpdate,
    PermissionOverrideRequest,
    PermissionOverrideResponse,
)
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    Channel,
    ChannelPermissionOverride,
    ChannelType,
    CommunityServer,
    MembershipState,
    Message,
    OverrideTargetType,
    Permission,
    ServerMember,
    ServerRole,
)
from orbitchat.permissions.service import (
    channel_permissions,
    evaluate_permissions,
    require_permission,
    users_with_permission,
)
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.uploads.lifecycle import retire_message_files


class ChannelService:
    def __init__(self, session: AsyncSession) -> None:
        self.session = session

    async def _channel(self, channel_id: UUID, *, lock: bool = False) -> Channel:
        statement = select(Channel).where(Channel.id == channel_id)
        if lock:
            statement = statement.with_for_update().execution_options(populate_existing=True)
        channel = await self.session.scalar(statement)
        if channel is None:
            raise ApiError(404, "channel_not_found", "Channel not found")
        return channel

    async def _lock_server_order(self, server_id: UUID) -> None:
        await self.session.scalar(
            select(CommunityServer.id).where(CommunityServer.id == server_id).with_for_update()
        )

    async def _validate_category(
        self, server_id: UUID, channel_type: ChannelType, category_id: UUID | None
    ) -> None:
        if channel_type is ChannelType.CATEGORY:
            if category_id is not None:
                raise ApiError(422, "invalid_category", "Category channels cannot be nested")
            return
        if category_id is None:
            return
        category = await self.session.get(Channel, category_id)
        if (
            category is None
            or category.server_id != server_id
            or category.type is not ChannelType.CATEGORY
        ):
            raise ApiError(422, "invalid_category", "Category must belong to this server")

    async def _visible_users(self, channel: Channel) -> set[UUID]:
        return await users_with_permission(
            self.session,
            server_id=channel.server_id,
            channel=channel,
            permission=Permission.VIEW_CHANNEL,
        )

    async def list(self, user_id: UUID, server_id: UUID) -> list[ChannelResponse]:
        context = await evaluate_permissions(self.session, server_id=server_id, user_id=user_id)
        channels = list(
            (
                await self.session.scalars(
                    select(Channel)
                    .where(Channel.server_id == server_id)
                    .order_by(Channel.position, Channel.id)
                )
            ).all()
        )
        visible: list[ChannelResponse] = []
        overrides: dict[UUID, list[ChannelPermissionOverride]] = {}
        if channels:
            for override in (
                await self.session.scalars(
                    select(ChannelPermissionOverride).where(
                        ChannelPermissionOverride.channel_id.in_(
                            [channel.id for channel in channels]
                        )
                    )
                )
            ).all():
                overrides.setdefault(override.channel_id, []).append(override)
        for channel in channels:
            if channel_permissions(context, channel, overrides.get(channel.id, [])) & int(
                Permission.VIEW_CHANNEL
            ):
                visible.append(channel_response(channel))
        return visible

    async def get(self, user_id: UUID, channel_id: UUID) -> ChannelResponse:
        channel = await self._channel(channel_id)
        permissions = await evaluate_permissions(
            self.session, server_id=channel.server_id, user_id=user_id, channel=channel
        )
        if not permissions.has(Permission.VIEW_CHANNEL):
            raise ApiError(404, "channel_not_found", "Channel not found")
        return channel_response(channel)

    async def create(
        self,
        context: AuthContext,
        server_id: UUID,
        payload: ChannelCreate,
        request_id: str,
    ) -> ChannelResponse:
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_CHANNELS,
        )
        await self._lock_server_order(server_id)
        await self._validate_category(server_id, payload.type, payload.category_id)
        if payload.slowmode_seconds and payload.type is not ChannelType.TEXT:
            raise ApiError(422, "invalid_slowmode", "Slowmode requires a text channel")
        max_position = await self.session.scalar(
            select(func.max(Channel.position)).where(Channel.server_id == server_id)
        )
        now = datetime.now(UTC)
        channel = Channel(
            server_id=server_id,
            category_id=payload.category_id,
            type=payload.type,
            name=payload.name,
            topic=payload.topic,
            position=(max_position if max_position is not None else -1) + 1,
            is_private=payload.is_private,
            media_settings=payload.media_settings.model_dump(exclude_none=True),
            slowmode_seconds=payload.slowmode_seconds,
            created_at=now,
            updated_at=now,
        )
        self.session.add(channel)
        await self.session.flush()
        if payload.position is not None:
            await self._move_channel(channel, payload.position)
        await self._event_and_audit(context, channel, "channel.created", request_id, now)
        await self.session.commit()
        await self.session.refresh(channel)
        return channel_response(channel)

    async def _move_channel(self, channel: Channel, requested_position: int) -> None:
        max_position = await self.session.scalar(
            select(func.max(Channel.position)).where(Channel.server_id == channel.server_id)
        )
        highest = max_position if max_position is not None else channel.position
        desired = min(max(requested_position, 0), highest)
        old = channel.position
        if desired == old:
            return
        offset = highest + 2
        channel.position = highest + 1
        await self.session.flush()
        if desired < old:
            await self.session.execute(
                update(Channel)
                .where(
                    Channel.server_id == channel.server_id,
                    Channel.position >= desired,
                    Channel.position < old,
                )
                .values(position=Channel.position + offset)
            )
            await self.session.execute(
                update(Channel)
                .where(
                    Channel.server_id == channel.server_id,
                    Channel.position >= desired + offset,
                    Channel.position < old + offset,
                )
                .values(position=Channel.position - offset + 1)
            )
        else:
            await self.session.execute(
                update(Channel)
                .where(
                    Channel.server_id == channel.server_id,
                    Channel.position > old,
                    Channel.position <= desired,
                )
                .values(position=Channel.position + offset)
            )
            await self.session.execute(
                update(Channel)
                .where(
                    Channel.server_id == channel.server_id,
                    Channel.position > old + offset,
                    Channel.position <= desired + offset,
                )
                .values(position=Channel.position - offset - 1)
            )
        channel.position = desired
        await self.session.flush()

    async def update(
        self,
        context: AuthContext,
        channel_id: UUID,
        payload: ChannelUpdate,
        request_id: str,
    ) -> ChannelResponse:
        fields = payload.model_fields_set - {"reason"}
        if fields & {"category_id", "position"}:
            candidate = await self._channel(channel_id)
            await self._lock_server_order(candidate.server_id)
        channel = await self._channel(channel_id, lock=True)
        await require_permission(
            self.session,
            server_id=channel.server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_CHANNELS,
            channel=channel,
        )
        previous_slowmode_seconds = (
            channel.slowmode_seconds if "slowmode_seconds" in fields else None
        )
        previous_viewers = await self._visible_users(channel)
        category_id = payload.category_id if "category_id" in fields else channel.category_id
        await self._validate_category(channel.server_id, channel.type, category_id)
        if "name" in fields:
            if payload.name is None:
                raise ApiError(422, "validation_failed", "Channel name cannot be null")
            channel.name = payload.name
        if "topic" in fields:
            channel.topic = payload.topic
        if "category_id" in fields:
            channel.category_id = payload.category_id
        if "is_private" in fields:
            if payload.is_private is None:
                raise ApiError(422, "validation_failed", "Private state cannot be null")
            channel.is_private = payload.is_private
        if "media_settings" in fields:
            if payload.media_settings is None:
                raise ApiError(422, "validation_failed", "Media settings cannot be null")
            channel.media_settings = payload.media_settings.model_dump(exclude_none=True)
        if "slowmode_seconds" in fields:
            if payload.slowmode_seconds is None:
                raise ApiError(422, "validation_failed", "Slowmode cannot be null")
            if channel.type is not ChannelType.TEXT and payload.slowmode_seconds:
                raise ApiError(422, "invalid_slowmode", "Slowmode requires a text channel")
            channel.slowmode_seconds = payload.slowmode_seconds
        if "position" in fields:
            if payload.position is None:
                raise ApiError(422, "validation_failed", "Channel position cannot be null")
            await self._move_channel(channel, payload.position)
        now = datetime.now(UTC)
        channel.updated_at = now
        await self._event_and_audit(
            context,
            channel,
            "channel.updated",
            request_id,
            now,
            fields,
            reason=payload.reason,
            previous_slowmode_seconds=previous_slowmode_seconds,
            previous_viewers=previous_viewers,
        )
        await self.session.commit()
        await self.session.refresh(channel)
        return channel_response(channel)

    async def delete(self, context: AuthContext, channel_id: UUID, request_id: str) -> None:
        candidate = await self._channel(channel_id)
        await self._lock_server_order(candidate.server_id)
        channel = await self._channel(channel_id, lock=True)
        await require_permission(
            self.session,
            server_id=channel.server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_CHANNELS,
            channel=channel,
        )
        now = datetime.now(UTC)
        await retire_message_files(
            self.session, select(Message.id).where(Message.channel_id == channel.id)
        )
        await self._event_and_audit(context, channel, "channel.deleted", request_id, now)
        server_id = channel.server_id
        removed_position = channel.position
        await self.session.delete(channel)
        await self.session.flush()
        max_position = await self.session.scalar(
            select(func.max(Channel.position)).where(Channel.server_id == server_id)
        )
        if max_position is not None and removed_position <= max_position:
            offset = max_position + 2
            await self.session.execute(
                update(Channel)
                .where(Channel.server_id == server_id, Channel.position > removed_position)
                .values(position=Channel.position + offset)
            )
            await self.session.execute(
                update(Channel)
                .where(
                    Channel.server_id == server_id,
                    Channel.position > removed_position + offset,
                )
                .values(position=Channel.position - offset - 1)
            )
        await self.session.commit()

    async def set_override(
        self,
        context: AuthContext,
        channel_id: UUID,
        target_type: OverrideTargetType,
        target_id: UUID,
        payload: PermissionOverrideRequest,
        request_id: str,
    ) -> PermissionOverrideResponse:
        channel = await self._channel(channel_id, lock=True)
        await require_permission(
            self.session,
            server_id=channel.server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_CHANNELS,
            channel=channel,
        )
        await self._validate_override_target(channel.server_id, target_type, target_id)
        previous_viewers = await self._visible_users(channel)
        override_id = uuid7()
        row = (
            await self.session.execute(
                insert(ChannelPermissionOverride)
                .values(
                    id=override_id,
                    channel_id=channel.id,
                    target_type=target_type,
                    target_id=target_id,
                    allow_permissions=payload.allow_permissions,
                    deny_permissions=payload.deny_permissions,
                )
                .on_conflict_do_update(
                    constraint="uq_channel_overrides_target",
                    set_={
                        "allow_permissions": payload.allow_permissions,
                        "deny_permissions": payload.deny_permissions,
                    },
                )
                .returning(ChannelPermissionOverride)
            )
        ).scalar_one()
        now = datetime.now(UTC)
        await self._event_and_audit(
            context,
            channel,
            "channel.override_updated",
            request_id,
            now,
            previous_viewers=previous_viewers,
        )
        await self.session.commit()
        return PermissionOverrideResponse(
            id=row.id,
            channel_id=row.channel_id,
            target_type=row.target_type,
            target_id=row.target_id,
            allow_permissions=row.allow_permissions,
            deny_permissions=row.deny_permissions,
        )

    async def delete_override(
        self,
        context: AuthContext,
        channel_id: UUID,
        target_type: OverrideTargetType,
        target_id: UUID,
        request_id: str,
    ) -> None:
        channel = await self._channel(channel_id, lock=True)
        await require_permission(
            self.session,
            server_id=channel.server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_CHANNELS,
            channel=channel,
        )
        previous_viewers = await self._visible_users(channel)
        await self.session.execute(
            delete(ChannelPermissionOverride).where(
                ChannelPermissionOverride.channel_id == channel_id,
                ChannelPermissionOverride.target_type == target_type,
                ChannelPermissionOverride.target_id == target_id,
            )
        )
        now = datetime.now(UTC)
        await self._event_and_audit(
            context,
            channel,
            "channel.override_deleted",
            request_id,
            now,
            previous_viewers=previous_viewers,
        )
        await self.session.commit()

    async def _validate_override_target(
        self, server_id: UUID, target_type: OverrideTargetType, target_id: UUID
    ) -> None:
        if target_type is OverrideTargetType.ROLE:
            target = await self.session.scalar(
                select(ServerRole.id).where(
                    ServerRole.id == target_id, ServerRole.server_id == server_id
                )
            )
        else:
            target = await self.session.scalar(
                select(ServerMember.id).where(
                    ServerMember.id == target_id,
                    ServerMember.server_id == server_id,
                    ServerMember.state == MembershipState.ACTIVE,
                )
            )
        if target is None:
            raise ApiError(404, "override_target_not_found", "Permission target not found")

    async def _event_and_audit(
        self,
        context: AuthContext,
        channel: Channel,
        action: str,
        request_id: str,
        now: datetime,
        fields: set[str] | None = None,
        *,
        reason: str | None = None,
        previous_slowmode_seconds: int | None = None,
        previous_viewers: set[UUID] | None = None,
    ) -> None:
        event_type = "channel.deleted" if action == "channel.deleted" else "channel.updated"
        if action == "channel.created":
            event_type = "channel.created"
        # Flush only before calculating the post-mutation view. Refreshes must
        # not restore an identity-map snapshot of the previous override.
        await self.session.flush()
        viewers = await users_with_permission(
            self.session,
            server_id=channel.server_id,
            channel=channel,
            permission=Permission.VIEW_CHANNEL,
            fresh=True,
        )
        lost = (previous_viewers or set()) - viewers
        # Allocate every stream in one global order, including invalidations.
        # Separate lost/current fanouts could acquire overlapping streams in
        # opposite orders during mutations in different channels.
        await enqueue_events(
            self.session,
            recipient_user_ids=viewers | lost,
            event_type=event_type,
            occurred_at=now,
            data={
                "server_id": str(channel.server_id),
                "channel_id": str(channel.id),
                "action": action,
                "slowmode_seconds": channel.slowmode_seconds,
            },
            recipient_overrides={
                user_id: (
                    "channel.deleted",
                    {"server_id": str(channel.server_id), "channel_id": str(channel.id)},
                )
                for user_id in lost
            },
        )
        metadata: dict[str, object] = {"fields": sorted(fields)} if fields is not None else {}
        if previous_slowmode_seconds is not None:
            metadata["previous_slowmode_seconds"] = previous_slowmode_seconds
            metadata["slowmode_seconds"] = channel.slowmode_seconds
        elif action == "channel.created" and channel.slowmode_seconds:
            metadata["slowmode_seconds"] = channel.slowmode_seconds
        if reason is not None:
            metadata["reason"] = reason
        add_audit_event(
            self.session,
            action=action,
            request_id=request_id,
            occurred_at=now,
            server_id=channel.server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="channel",
            target_id=channel.id,
            metadata_safe=metadata,
        )
