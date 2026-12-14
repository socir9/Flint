from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from uuid import UUID

from livekit import api
from redis.exceptions import RedisError
from sqlalchemy import func, select, update
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.livekit import LiveKitAdapter, participant_publish_sources
from orbitchat.adapters.redis import RedisAdapter
from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    Channel,
    ChannelType,
    DirectCall,
    DirectConversation,
    MediaParticipant,
    MediaParticipantState,
    MediaResourceType,
    MediaRoomGrant,
    MediaWebhookEvent,
    Permission,
)
from orbitchat.media.calls import DirectCallResponse
from orbitchat.media.rooms import (
    ParsedMediaRoom,
    direct_call_room,
    parse_media_room,
    parse_participant_identity,
    participant_identity,
    voice_channel_room,
)
from orbitchat.media.schemas import MediaPublishSource, MediaTokenRequest, MediaTokenResponse
from orbitchat.messages.service import MessageService, member_timed_out
from orbitchat.moderation.evictions import (
    attempt_after_commit,
    media_participant_allowed,
    schedule_participant_eviction,
)
from orbitchat.permissions.service import evaluate_permissions, users_with_permission
from orbitchat.realtime.outbox import enqueue_events

SOURCE_ORDER = {
    MediaPublishSource.MICROPHONE: 0,
    MediaPublishSource.CAMERA: 1,
    MediaPublishSource.SCREEN_SHARE: 2,
    MediaPublishSource.SCREEN_SHARE_AUDIO: 3,
}
PARTICIPANT_EVENT_STATES = {
    "participant_joined": MediaParticipantState.JOINED,
    "participant_left": MediaParticipantState.LEFT,
    "participant_connection_aborted": MediaParticipantState.ABORTED,
}


@dataclass(frozen=True, slots=True)
class AuthorizedMediaResource:
    room_name: str
    resource_type: MediaResourceType
    resource_id: UUID


class MediaService:
    def __init__(
        self,
        session: AsyncSession,
        redis: RedisAdapter,
        livekit: LiveKitAdapter,
        settings: Settings,
    ) -> None:
        self.session = session
        self.redis = redis
        self.livekit = livekit
        self.settings = settings
        self._unauthorized_joins: list[UUID] = []

    async def issue_token(
        self,
        context: AuthContext,
        payload: MediaTokenRequest,
        request_id: str,
    ) -> MediaTokenResponse:
        await self._rate_limit(context.user.id)
        sources = sorted(payload.publish_sources, key=SOURCE_ORDER.__getitem__)
        resource = await self._authorize_token_resource(context.user.id, payload, sources)
        now = datetime.now(UTC)
        expires_at = now + timedelta(seconds=self.settings.livekit_token_ttl_seconds)
        grant_id = uuid7()
        identity = participant_identity(context.user.id, context.session.id)
        source_values = [source.value for source in sources]
        token = self.livekit.issue_participant_token(
            room_name=resource.room_name,
            participant_identity=identity,
            participant_name=context.user.display_name,
            publish_sources=source_values,
            attributes={
                **(
                    {"orbitchat_video_receive_codecs": ",".join(payload.video_receive_codecs)}
                    if payload.video_receive_codecs is not None
                    else {}
                ),
                "orbitchat_grant_id": str(grant_id),
                "orbitchat_user_id": str(context.user.id),
                "orbitchat_session_id": str(context.session.id),
                "orbitchat_resource_type": resource.resource_type.value,
                "orbitchat_resource_id": str(resource.resource_id),
            },
        )
        self.session.add(
            MediaRoomGrant(
                id=grant_id,
                user_id=context.user.id,
                session_id=context.session.id,
                resource_type=resource.resource_type,
                resource_id=resource.resource_id,
                room_name=resource.room_name,
                participant_identity=identity,
                publish_sources=source_values,
                issued_at=now,
                expires_at=expires_at,
            )
        )
        add_audit_event(
            self.session,
            action="media.token_issued",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type=resource.resource_type.value,
            target_id=resource.resource_id,
            metadata_safe={"publish_sources": source_values, "expires_at": expires_at.isoformat()},
        )
        await self.session.commit()
        return MediaTokenResponse(
            server_url=str(self.settings.livekit_public_url).rstrip("/"),
            participant_token=token,
            room_name=resource.room_name,
            participant_identity=identity,
            resource_type=resource.resource_type,
            resource_id=resource.resource_id,
            publish_sources=sources,
            expires_at=expires_at,
        )

    async def process_webhook(self, event: api.WebhookEvent) -> bool:
        event_id = str(event.id)
        event_type = str(event.event)
        if not event_id or len(event_id) > 64 or not event_type or len(event_type) > 64:
            raise ApiError(400, "invalid_livekit_webhook", "LiveKit webhook is invalid")
        now = datetime.now(UTC)
        occurred_at = self._event_time(int(event.created_at), now)
        room_name = str(event.room.name) or None
        identity = str(event.participant.identity) or None
        inserted = await self.session.scalar(
            insert(MediaWebhookEvent)
            .values(
                id=event_id,
                event_type=event_type,
                room_name=room_name,
                participant_identity=identity,
                event_created_at=occurred_at,
                received_at=now,
            )
            .on_conflict_do_nothing(index_elements=[MediaWebhookEvent.id])
            .returning(MediaWebhookEvent.id)
        )
        if inserted is None:
            return False
        if room_name is None:
            await self.session.commit()
            return True
        try:
            room = parse_media_room(room_name)
        except ValueError:
            await self.session.commit()
            return True
        if event_type in {"room_started", "room_finished"}:
            await self._process_room_state(room, room_name, event_type, occurred_at)
        elif event_type in PARTICIPANT_EVENT_STATES and identity is not None:
            await self._process_participant_state(
                room,
                room_name,
                identity,
                event_id,
                PARTICIPANT_EVENT_STATES[event_type],
                occurred_at,
                participant_publish_sources(event.participant),
            )
        await self.session.commit()
        # A still-valid join token must not outlive a kick, ban or timeout.
        pending, self._unauthorized_joins = self._unauthorized_joins, []
        await attempt_after_commit(self.session, self.livekit, pending)
        return True

    async def _rate_limit(self, user_id: UUID) -> None:
        try:
            allowed, retry_after = await self.redis.rate_limit(
                f"rate:media-token:{user_id}",
                self.settings.media_token_rate_limit_attempts,
                self.settings.media_token_rate_limit_window_seconds,
            )
        except (RedisError, OSError, ConnectionError) as exc:
            raise ApiError(
                503, "media_authorization_unavailable", "Media authorization unavailable"
            ) from exc
        if not allowed:
            raise ApiError(
                429,
                "media_token_rate_limited",
                "Too many media token requests",
                headers={"Retry-After": str(max(retry_after, 1))},
            )

    async def _authorize_token_resource(
        self,
        user_id: UUID,
        payload: MediaTokenRequest,
        sources: list[MediaPublishSource],
    ) -> AuthorizedMediaResource:
        if payload.resource_type is MediaResourceType.DIRECT_CALL:
            scope = await MessageService(self.session, self.settings).direct_scope(
                user_id, payload.resource_id, interactive=True
            )
            if scope.conversation is None:  # pragma: no cover - direct scope invariant
                raise RuntimeError("direct call scope is unavailable")
            # Share the signaling lock: a token must belong to the invitation
            # observed here, even if another device starts/ends a call concurrently.
            await self.session.scalar(
                select(DirectConversation)
                .where(DirectConversation.id == scope.conversation.id)
                .with_for_update()
            )
            call = await self.session.get(DirectCall, scope.conversation.id, populate_existing=True)
            if call is not None and (
                call.state != "accepted" or call.expires_at <= datetime.now(UTC)
            ):
                raise ApiError(409, "call_unavailable", "This call is no longer available")
            call_id = call.call_id if call is not None and call.state == "accepted" else None
            return AuthorizedMediaResource(
                direct_call_room(scope.conversation.id, call_id),
                MediaResourceType.DIRECT_CALL,
                scope.conversation.id,
            )
        channel = await self.session.get(Channel, payload.resource_id)
        if channel is None or channel.type is not ChannelType.VOICE:
            raise ApiError(404, "voice_channel_not_found", "Voice channel not found")
        permissions = await evaluate_permissions(
            self.session, server_id=channel.server_id, user_id=user_id, channel=channel
        )
        if not permissions.has(Permission.VIEW_CHANNEL):
            raise ApiError(404, "voice_channel_not_found", "Voice channel not found")
        if permissions.timeout_until is not None:
            raise member_timed_out(permissions.timeout_until)
        if not permissions.has(Permission.CONNECT):
            raise ApiError(403, "media_connect_denied", "Voice channel connection denied")
        source_set = set(sources)
        if source_set & {
            MediaPublishSource.MICROPHONE,
            MediaPublishSource.CAMERA,
        } and not permissions.has(Permission.SPEAK):
            raise ApiError(403, "media_publish_denied", "Voice or camera publishing denied")
        if MediaPublishSource.CAMERA in source_set and not bool(
            channel.media_settings.get("video_enabled", True)
        ):
            raise ApiError(403, "media_camera_disabled", "Camera is disabled for this channel")
        if source_set & {
            MediaPublishSource.SCREEN_SHARE,
            MediaPublishSource.SCREEN_SHARE_AUDIO,
        }:
            if not permissions.has(Permission.STREAM):
                raise ApiError(403, "media_stream_denied", "Screen sharing denied")
            if not bool(channel.media_settings.get("screen_share_enabled", True)):
                raise ApiError(
                    403,
                    "media_screen_share_disabled",
                    "Screen sharing is disabled for this channel",
                )
        return AuthorizedMediaResource(
            voice_channel_room(channel.server_id, channel.id),
            MediaResourceType.VOICE_CHANNEL,
            channel.id,
        )

    async def _process_participant_state(
        self,
        room: ParsedMediaRoom,
        room_name: str,
        identity: str,
        event_id: str,
        state: MediaParticipantState,
        occurred_at: datetime,
        publish_sources: frozenset[str],
    ) -> None:
        try:
            parsed_identity = parse_participant_identity(identity)
        except ValueError:
            return
        grant = await self.session.scalar(
            select(MediaRoomGrant)
            .where(
                MediaRoomGrant.room_name == room_name,
                MediaRoomGrant.participant_identity == identity,
                MediaRoomGrant.user_id == parsed_identity.user_id,
                MediaRoomGrant.session_id == parsed_identity.session_id,
                MediaRoomGrant.resource_type == room.resource_type,
                MediaRoomGrant.resource_id == room.resource_id,
            )
            .order_by(MediaRoomGrant.expires_at.desc())
            .limit(1)
        )
        if state is MediaParticipantState.JOINED:
            allowed = await media_participant_allowed(
                self.session,
                room_name,
                identity,
                publish_sources,
            )
            if not allowed:
                # Signed webhooks can arrive after grant retention or revocation.
                # Persist the removal even if this token has already expired.
                from orbitchat.db.models import User

                if await self.session.get(User, parsed_identity.user_id) is not None:
                    eviction_id = await schedule_participant_eviction(
                        self.session,
                        user_id=parsed_identity.user_id,
                        room_name=room_name,
                        participant_identity=identity,
                        now=datetime.now(UTC),
                    )
                    if eviction_id is not None:
                        self._unauthorized_joins.append(eviction_id)
                return
        if grant is None:
            return
        if state is MediaParticipantState.JOINED and occurred_at > grant.expires_at + timedelta(
            seconds=self.settings.livekit_webhook_clock_skew_seconds
        ):
            return
        recipients = await self._authorized_recipients(room, parsed_identity.user_id)
        if not recipients:
            if (
                state is MediaParticipantState.JOINED
                and room.resource_type is MediaResourceType.VOICE_CHANNEL
            ):
                eviction_id = await schedule_participant_eviction(
                    self.session,
                    user_id=parsed_identity.user_id,
                    room_name=room_name,
                    participant_identity=identity,
                    now=datetime.now(UTC),
                )
                if eviction_id is not None:
                    self._unauthorized_joins.append(eviction_id)
            return
        await self.session.execute(
            select(func.pg_advisory_xact_lock(func.hashtextextended(f"{room_name}:{identity}", 0)))
        )
        participant = await self.session.scalar(
            select(MediaParticipant)
            .where(
                MediaParticipant.room_name == room_name,
                MediaParticipant.participant_identity == identity,
            )
            .with_for_update()
        )
        if participant is None:
            participant = MediaParticipant(
                id=uuid7(),
                room_name=room_name,
                participant_identity=identity,
                user_id=parsed_identity.user_id,
                session_id=parsed_identity.session_id,
                resource_type=room.resource_type,
                resource_id=room.resource_id,
                state=state,
                joined_at=occurred_at,
                left_at=None if state is MediaParticipantState.JOINED else occurred_at,
                last_event_at=occurred_at,
                last_event_id=event_id,
            )
            self.session.add(participant)
        else:
            if occurred_at < participant.last_event_at:
                return
            participant.state = state
            participant.last_event_at = occurred_at
            participant.last_event_id = event_id
            if state is MediaParticipantState.JOINED:
                participant.joined_at = occurred_at
                participant.left_at = None
            else:
                participant.left_at = occurred_at
        data = {
            "room_name": room_name,
            "resource_type": room.resource_type.value,
            "resource_id": str(room.resource_id),
            "user_id": str(parsed_identity.user_id),
            "participant_identity": identity,
            "state": state.value,
        }
        if room.server_id is not None:
            data["server_id"] = str(room.server_id)
            data["channel_id"] = str(room.resource_id)
            event_type = "voice_channel.membership_changed"
        else:
            data["conversation_id"] = str(room.resource_id)
            event_type = "call.state_changed"
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type=event_type,
            occurred_at=occurred_at,
            data=data,
        )

    async def _process_room_state(
        self,
        room: ParsedMediaRoom,
        room_name: str,
        event_type: str,
        occurred_at: datetime,
    ) -> None:
        if room.resource_type is not MediaResourceType.DIRECT_CALL:
            return
        # A room name contains the invitation generation; delayed room_finished
        # from a previous call cannot end a newer call in the same conversation.
        await self.session.scalar(
            select(DirectConversation)
            .where(DirectConversation.id == room.resource_id)
            .with_for_update()
        )
        grant = await self.session.scalar(
            select(MediaRoomGrant)
            .where(MediaRoomGrant.room_name == room_name)
            .order_by(MediaRoomGrant.issued_at.desc())
            .limit(1)
        )
        if grant is None:
            return
        call = await self.session.get(DirectCall, room.resource_id, populate_existing=True)
        call_data = None
        state = "started" if event_type == "room_started" else "ended"
        if state == "ended":
            await self.session.execute(
                update(MediaParticipant)
                .where(
                    MediaParticipant.room_name == room_name,
                    MediaParticipant.state == MediaParticipantState.JOINED,
                )
                .values(state=MediaParticipantState.LEFT, left_at=occurred_at)
            )
            if room.call_id is not None:
                if call is None or call.call_id != room.call_id or call.state != "accepted":
                    return
                call.state = "ended"
                call_data = DirectCallResponse.model_validate(call).model_dump(mode="json")
            elif (
                call is not None
                and call.state == "accepted"
                and grant.issued_at >= call.expires_at - timedelta(hours=24)
            ):
                # Compatibility for a call already connected before this upgrade.
                # The accepted-state TTL encodes its start; an older room grant
                # cannot retire a newly accepted invitation.
                call.state = "ended"
                call_data = DirectCallResponse.model_validate(call).model_dump(mode="json")
        elif room.call_id is not None and (call is None or call.call_id != room.call_id):
            return
        recipients = await self._authorized_recipients(room, None)
        if not recipients:
            return
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="call.state_changed",
            occurred_at=occurred_at,
            data={
                "room_name": room_name,
                "resource_type": room.resource_type.value,
                "resource_id": str(room.resource_id),
                "conversation_id": str(room.resource_id),
                "state": state,
                **({"call": call_data} if call_data is not None else {}),
            },
        )

    async def _authorized_recipients(
        self, room: ParsedMediaRoom, acting_user_id: UUID | None
    ) -> set[UUID]:
        try:
            if room.resource_type is MediaResourceType.DIRECT_CALL:
                if acting_user_id is None:
                    grant = await self.session.scalar(
                        select(MediaRoomGrant)
                        .where(
                            MediaRoomGrant.resource_type == MediaResourceType.DIRECT_CALL,
                            MediaRoomGrant.resource_id == room.resource_id,
                        )
                        .order_by(MediaRoomGrant.issued_at.desc())
                        .limit(1)
                    )
                    if grant is None:
                        return set()
                    acting_user_id = grant.user_id
                scope = await MessageService(self.session, self.settings).direct_scope(
                    acting_user_id, room.resource_id, interactive=True
                )
                return set(scope.recipients)
            if room.server_id is None:
                return set()
            channel = await self.session.get(Channel, room.resource_id)
            if (
                channel is None
                or channel.server_id != room.server_id
                or channel.type is not ChannelType.VOICE
            ):
                return set()
            if acting_user_id is not None:
                permissions = await evaluate_permissions(
                    self.session,
                    server_id=room.server_id,
                    user_id=acting_user_id,
                    channel=channel,
                )
                if not permissions.has(Permission.VIEW_CHANNEL) or not permissions.has(
                    Permission.CONNECT
                ):
                    return set()
            return await users_with_permission(
                self.session,
                server_id=room.server_id,
                channel=channel,
                permission=Permission.VIEW_CHANNEL,
            )
        except ApiError:
            return set()

    @staticmethod
    def _event_time(value: int, fallback: datetime) -> datetime:
        if value <= 0:
            return fallback
        try:
            return datetime.fromtimestamp(value, UTC)
        except (OverflowError, OSError, ValueError):
            return fallback
