from __future__ import annotations

from datetime import UTC, datetime, timedelta
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import func, select

from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    DeviceSession,
    MediaEviction,
    MediaParticipant,
    MediaParticipantState,
    MediaResourceType,
    MediaRoomGrant,
    MediaWebhookEvent,
    OutboxEvent,
)
from orbitchat.db.session import Database
from orbitchat.maintenance.service import RetentionService
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


async def test_retention_cleanup_preserves_pending_replay_and_active_media_state(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, _, _ = register(api_client, "retention.user")
    user_id = UUID(api_client.get("/api/v1/users/me", headers=authorization(token)).json()["id"])
    old = datetime.now(UTC) - timedelta(days=10)
    fresh = datetime.now(UTC)
    resource_id = uuid7()
    old_room = f"oc_v1_dm_{resource_id.hex}"
    active_room = f"oc_v1_dm_{uuid7().hex}"

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            device_session = await session.scalar(
                select(DeviceSession).where(DeviceSession.user_id == user_id)
            )
            assert device_session is not None
            identity = f"oc_u_{user_id.hex}_s_{device_session.id.hex}"
            old_webhook = MediaWebhookEvent(
                id="EV_retention_old",
                event_type="participant_left",
                room_name=old_room,
                participant_identity=identity,
                event_created_at=old,
                received_at=old,
            )
            active_webhook = MediaWebhookEvent(
                id="EV_retention_active",
                event_type="participant_joined",
                room_name=active_room,
                participant_identity=identity,
                event_created_at=old,
                received_at=old,
            )
            fresh_webhook = MediaWebhookEvent(
                id="EV_retention_fresh",
                event_type="room_started",
                room_name=None,
                participant_identity=None,
                event_created_at=fresh,
                received_at=fresh,
            )
            session.add_all([old_webhook, active_webhook, fresh_webhook])
            await session.flush()
            session.add_all(
                [
                    MediaParticipant(
                        room_name=old_room,
                        participant_identity=identity,
                        user_id=user_id,
                        session_id=device_session.id,
                        resource_type=MediaResourceType.DIRECT_CALL,
                        resource_id=resource_id,
                        state=MediaParticipantState.LEFT,
                        joined_at=old,
                        left_at=old,
                        last_event_at=old,
                        last_event_id=old_webhook.id,
                    ),
                    MediaParticipant(
                        room_name=active_room,
                        participant_identity=identity,
                        user_id=user_id,
                        session_id=device_session.id,
                        resource_type=MediaResourceType.DIRECT_CALL,
                        resource_id=uuid7(),
                        state=MediaParticipantState.JOINED,
                        joined_at=old,
                        left_at=None,
                        last_event_at=old,
                        last_event_id=active_webhook.id,
                    ),
                    MediaRoomGrant(
                        user_id=user_id,
                        session_id=device_session.id,
                        resource_type=MediaResourceType.DIRECT_CALL,
                        resource_id=resource_id,
                        room_name=old_room,
                        participant_identity=identity,
                        publish_sources=[],
                        issued_at=old - timedelta(minutes=5),
                        expires_at=old,
                    ),
                    MediaRoomGrant(
                        user_id=user_id,
                        session_id=device_session.id,
                        resource_type=MediaResourceType.DIRECT_CALL,
                        resource_id=resource_id,
                        room_name=old_room,
                        participant_identity=identity,
                        publish_sources=[],
                        issued_at=fresh,
                        expires_at=fresh + timedelta(minutes=5),
                    ),
                    OutboxEvent(
                        recipient_user_id=user_id,
                        sequence=1,
                        event_type="server.updated",
                        occurred_at=old,
                        data={},
                        published_at=old,
                        publish_attempts=1,
                    ),
                    OutboxEvent(
                        recipient_user_id=user_id,
                        sequence=2,
                        event_type="server.updated",
                        occurred_at=old,
                        data={},
                        published_at=None,
                        publish_attempts=0,
                    ),
                    OutboxEvent(
                        recipient_user_id=user_id,
                        sequence=3,
                        event_type="server.updated",
                        occurred_at=fresh,
                        data={},
                        published_at=fresh,
                        publish_attempts=1,
                    ),
                    MediaEviction(
                        user_id=user_id,
                        room_name=old_room,
                        participant_identity=identity,
                        created_at=old,
                        next_attempt_at=old,
                        completed_at=old,
                        attempts=1,
                    ),
                    MediaEviction(
                        user_id=user_id,
                        room_name=active_room,
                        participant_identity=identity,
                        created_at=old,
                        next_attempt_at=old,
                        completed_at=None,
                        attempts=3,
                    ),
                ]
            )
            await session.commit()

        async with database.sessions() as session:
            result = await RetentionService(session, integration_settings).cleanup(limit=100)
            assert result.outbox_events == 1
            assert result.media_grants == 1
            assert result.media_participants == 1
            assert result.media_webhook_events == 1
            assert result.media_evictions == 1

        async with database.sessions() as session:
            remaining = list((await session.scalars(select(MediaEviction))).all())
            assert [item.room_name for item in remaining] == [active_room]

        async with database.sessions() as session:
            assert await session.scalar(select(func.count()).select_from(OutboxEvent)) == 2
            assert await session.scalar(select(func.count()).select_from(MediaRoomGrant)) == 1
            assert await session.scalar(select(func.count()).select_from(MediaParticipant)) == 1
            webhook_ids = set((await session.scalars(select(MediaWebhookEvent.id))).all())
            assert webhook_ids == {"EV_retention_active", "EV_retention_fresh"}
            pending = await session.scalar(select(OutboxEvent).where(OutboxEvent.sequence == 2))
            assert pending is not None and pending.published_at is None

        async with database.sessions() as session:
            second_result = await RetentionService(session, integration_settings).cleanup(limit=100)
            assert second_result.outbox_events == 0
            assert second_result.media_grants == 0
            assert second_result.media_participants == 0
            assert second_result.media_webhook_events == 0

        async with database.sessions() as session:
            assert await session.scalar(select(func.count()).select_from(OutboxEvent)) == 2
            assert await session.scalar(select(func.count()).select_from(MediaRoomGrant)) == 1
            assert await session.scalar(select(func.count()).select_from(MediaParticipant)) == 1
            assert await session.scalar(select(func.count()).select_from(MediaWebhookEvent)) == 2
    finally:
        await database.close()
