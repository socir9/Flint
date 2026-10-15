from __future__ import annotations

import asyncio
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.api.dependencies import authenticate_access_token
from orbitchat.communities.role_service import RoleService
from orbitchat.communities.schemas import RoleCreate, RoleUpdate
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import OutboxEvent, ReadState, ServerRole
from orbitchat.db.session import CancellationSafeAsyncSession, Database
from orbitchat.messages.service import MessageService
from orbitchat.presence.service import PresenceService
from orbitchat.realtime.outbox import enqueue_event
from orbitchat.realtime.publisher import OutboxPublisher
from orbitchat.realtime.schemas import PresenceStatus
from tests.helpers import authorization
from tests.integration.test_realtime import _account, _community

pytestmark = pytest.mark.integration


async def test_first_read_markers_are_atomic_and_monotonic(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, _ = _account(api_client, "owner")
    viewer_token, viewer = _account(api_client, "viewer")
    _, channel, _ = _community(api_client, token, viewer_token)
    messages = [
        api_client.post(
            f"/api/v1/channels/{channel}/messages",
            headers={**authorization(token), "Idempotency-Key": str(i)},
            json={"content": str(i)},
        ).json()["id"]
        for i in range(2)
    ]
    database = Database(integration_settings)
    barrier = asyncio.Barrier(2)

    class GatedSession(CancellationSafeAsyncSession):
        async def scalar(self, statement, *args, **kwargs):  # type: ignore[no-untyped-def]
            result = await super().scalar(statement, *args, **kwargs)
            if "FROM read_states" in str(statement) and result is None:
                await barrier.wait()
            return result

    async def mark(target: str) -> None:
        async with GatedSession(database.engine, expire_on_commit=False) as session:
            context = await authenticate_access_token(viewer_token, session, integration_settings)
            service = MessageService(session, integration_settings)
            scope = await service.channel_scope(context.user.id, UUID(channel), interactive=False)
            await service.update_read_state(context, scope, UUID(target), "test")

    try:
        await asyncio.wait_for(asyncio.gather(*(mark(m) for m in messages)), timeout=10)
        await mark(messages[0])
        async with database.sessions() as session:
            rows = list(
                await session.scalars(select(ReadState).where(ReadState.user_id == UUID(viewer)))
            )
            assert len(rows) == 1
            assert str(rows[0].last_read_message_id) == messages[-1]
    finally:
        await database.close()


async def test_role_reorders_share_parent_lock(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, _ = _account(api_client, "owner")
    viewer_token, _ = _account(api_client, "viewer")
    server, _, _ = _community(api_client, token, viewer_token)
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            context = await authenticate_access_token(token, session, integration_settings)
            roles = [
                await RoleService(session).create(context, UUID(server), RoleCreate(name=n), "test")
                for n in ("A", "B", "C")
            ]

        async def move(index: int, position: int) -> None:
            async with database.sessions() as session:
                context = await authenticate_access_token(token, session, integration_settings)
                await RoleService(session).update(
                    context, roles[index].id, RoleUpdate(position=position), "test"
                )

        await asyncio.wait_for(asyncio.gather(move(0, 3), move(1, 1)), timeout=10)
        async with database.sessions() as session:
            positions = sorted(
                await session.scalars(
                    select(ServerRole.position).where(ServerRole.server_id == UUID(server))
                )
            )
            assert positions == [0, 1, 2, 3]
    finally:
        await database.close()


async def test_two_connections_share_device_but_not_presence_ownership(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, viewer = _account(api_client, "viewer")
    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    try:
        async with database.sessions() as session:
            context = await authenticate_access_token(token, session, integration_settings)
            first = PresenceService(session, redis, integration_settings, connection_id=uuid7())
            second = PresenceService(session, redis, integration_settings, connection_id=uuid7())
            await first.set(context, PresenceStatus.ONLINE)
            await second.set(context, PresenceStatus.IDLE)
            assert await first.disconnect(context) == PresenceStatus.IDLE
            assert await second.aggregate(UUID(viewer)) == PresenceStatus.IDLE
            assert await second.disconnect(context) == PresenceStatus.OFFLINE
    finally:
        await redis.close()
        await database.close()


async def test_outbox_counter_at_smallint_limit_recovers(
    api_client: TestClient, integration_settings: Settings
) -> None:
    _, viewer = _account(api_client, "viewer")
    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    try:
        from datetime import UTC, datetime

        async with database.sessions() as session:
            event = await enqueue_event(
                session,
                recipient_user_id=UUID(viewer),
                event_type="server.updated",
                occurred_at=datetime.now(UTC),
                data={},
            )
            event.publish_attempts = 32_767
            await session.commit()
        assert await OutboxPublisher(database, redis, poll_seconds=0.1).publish_once() == 1
        async with database.sessions() as session:
            row = await session.scalar(
                select(OutboxEvent).where(OutboxEvent.recipient_user_id == UUID(viewer))
            )
            assert row is not None and row.published_at is not None
            assert row.publish_attempts == 32_767
    finally:
        await redis.close()
        await database.close()
