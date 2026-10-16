from __future__ import annotations

from datetime import UTC, datetime, timedelta
from unittest.mock import AsyncMock
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select, update

from orbitchat.api.dependencies import authenticate_access_token
from orbitchat.config import Settings
from orbitchat.db.models import AccountState, OutboxEvent, User
from orbitchat.db.session import Database
from orbitchat.maintenance.service import RetentionService
from orbitchat.messages.schemas import MessageCreate
from orbitchat.messages.service import MessageService
from orbitchat.realtime.authorization import project_event
from orbitchat.realtime.gateway import RealtimeConnection, load_replay
from orbitchat.realtime.outbox import enqueue_event
from orbitchat.realtime.publisher import outbox_event_envelope
from orbitchat.resources import ApplicationResources
from tests.helpers import authorization
from tests.integration.test_realtime import _account, _community

pytestmark = pytest.mark.integration


@pytest.mark.parametrize("blocking_owner", [False, True])
async def test_queued_profile_update_is_redacted_after_either_direction_of_block(
    api_client: TestClient, integration_settings: Settings, blocking_owner: bool
) -> None:
    owner_token, owner_id = _account(api_client, "profile_owner")
    viewer_token, viewer_id = _account(api_client, "profile_viewer")
    _community(api_client, owner_token, viewer_token)
    updated = api_client.patch(
        "/api/v1/users/me",
        headers=authorization(owner_token),
        json={"display_name": "Queued profile details"},
    )
    assert updated.status_code == 200
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            row = await session.scalar(
                select(OutboxEvent).where(
                    OutboxEvent.recipient_user_id == UUID(viewer_id),
                    OutboxEvent.event_type == "user.profile_updated",
                )
            )
            assert row is not None
            queued = outbox_event_envelope(row)
            assert (await project_event(session, UUID(viewer_id), queued)).data == queued.data
            blocker_token, target = (
                (owner_token, viewer_id) if blocking_owner else (viewer_token, owner_id)
            )
            block_url = f"/api/v1/blocks/{target}"
            assert (
                api_client.post(block_url, headers=authorization(blocker_token)).status_code == 204
            )
            assert (
                api_client.get(
                    f"/api/v1/users/{owner_id}/profile", headers=authorization(viewer_token)
                ).status_code
                == 404
            )
            denied = await project_event(session, UUID(viewer_id), queued)
            assert denied.type == "connection.heartbeat"
            assert denied.data == {}
            assert (denied.sequence, denied.event_id) == (queued.sequence, queued.event_id)
            assert (await project_event(session, UUID(owner_id), queued)).data == queued.data
            assert (
                api_client.delete(block_url, headers=authorization(blocker_token)).status_code
                == 204
            )
            assert (await project_event(session, UUID(viewer_id), queued)).data == queued.data
            await session.execute(
                update(User).where(User.id == UUID(owner_id)).values(state=AccountState.DISABLED)
            )
            await session.commit()
            disabled = await project_event(session, UUID(viewer_id), queued)
            assert disabled.type == "connection.heartbeat" and disabled.data == {}
    finally:
        await database.close()


async def test_stale_recipient_snapshot_rechecks_existing_override_and_replay(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    viewer_token, viewer = _account(api_client, "viewer")
    _, channel, member = _community(api_client, owner_token, viewer_token)
    headers = authorization(owner_token)
    url = f"/api/v1/channels/{channel}/permission-overrides/member/{member}"
    # Use an already cached override so refresh cannot hide an identity-map bug.
    assert api_client.put(url, headers=headers, json={"allow_permissions": 1}).status_code == 200
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            context = await authenticate_access_token(owner_token, session, integration_settings)
            service = MessageService(session, integration_settings)
            scope = await service.channel_scope(context.user.id, UUID(channel), interactive=True)
            assert UUID(viewer) in scope.recipients
            from orbitchat.db.models import Permission

            assert (
                api_client.put(
                    url, headers=headers, json={"deny_permissions": int(Permission.VIEW_CHANNEL)}
                ).status_code
                == 200
            )
            sent = await service.create(
                context, scope, MessageCreate(content="secret after revoke"), "after-revoke", "test"
            )
            rows = list(
                await session.scalars(
                    select(OutboxEvent).where(
                        OutboxEvent.recipient_user_id == UUID(viewer),
                        OutboxEvent.event_type == "message.created",
                    )
                )
            )
            assert not any(e.data["message"]["id"] == str(sent.message.id) for e in rows)
    finally:
        await database.close()


async def test_queued_payload_and_replay_are_redacted_after_private_change(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    viewer_token, viewer = _account(api_client, "viewer")
    server, channel, _ = _community(api_client, owner_token, viewer_token)
    sent = api_client.post(
        f"/api/v1/channels/{channel}/messages",
        headers={**authorization(owner_token), "Idempotency-Key": "before-revoke"},
        json={"content": "previously authorized secret"},
    )
    assert sent.status_code == 201
    database = Database(integration_settings)
    resources = ApplicationResources.create(integration_settings)
    try:
        async with database.sessions() as session:
            row = await session.scalar(
                select(OutboxEvent).where(
                    OutboxEvent.recipient_user_id == UUID(viewer),
                    OutboxEvent.event_type == "message.created",
                )
            )
            assert row is not None
            queued = outbox_event_envelope(row)
        assert (
            api_client.patch(
                f"/api/v1/channels/{channel}",
                headers=authorization(owner_token),
                json={"is_private": True},
            ).status_code
            == 200
        )
        async with database.sessions() as session:
            denied = await project_event(session, UUID(viewer), queued)
            assert denied.sequence == queued.sequence
            assert denied.event_id == queued.event_id
            assert denied.type == "connection.heartbeat" and denied.data == {}
            control = await project_event(session, UUID(server), queued)
            assert control.data == {}
            context = await authenticate_access_token(viewer_token, session, integration_settings)
        from typing import Any, cast

        transport = AsyncMock()
        connection = RealtimeConnection(
            cast(Any, transport), resources, integration_settings, context, after=0
        )
        await connection._send_event(queued)
        assert transport.send_json.call_args.args[0]["type"] == "connection.heartbeat"
        assert transport.send_json.call_args.args[0]["data"] == {}
        replay = await load_replay(resources, UUID(viewer), after=0, limit=500)
        assert replay.resync_reason is None
        invalidations = [e for e in replay.events if e.type == "channel.deleted"]
        assert invalidations[-1].data == {"server_id": server, "channel_id": channel}
        assert [e.sequence for e in replay.events] == list(range(1, replay.current_sequence + 1))
        for event in replay.events:
            await connection._send_event(event)
        assert not any(
            "secret" in str(call.args[0]["data"]) for call in transport.send_json.await_args_list
        )
        with api_client.websocket_connect(
            "/api/v1/realtime?after=0", headers=authorization(viewer_token)
        ) as socket:
            ready = socket.receive_json()
            assert ready["type"] == "connection.ready"
            received = [socket.receive_json() for _ in range(ready["data"]["current_sequence"])]
            assert not any("secret" in str(frame["data"]) for frame in received)
        # A still-authorized owner receives the immutable original payload.
        owner_id = api_client.get("/api/v1/users/me", headers=authorization(owner_token)).json()[
            "id"
        ]
        async with database.sessions() as session:
            allowed = await project_event(session, UUID(owner_id), queued)
            assert allowed.data["message"]["content"] == "previously authorized secret"
    finally:
        await resources.close()
        await database.close()


async def test_replay_internal_and_tail_gaps_and_old_event_time_retention(
    api_client: TestClient, integration_settings: Settings
) -> None:
    _, viewer = _account(api_client, "viewer")
    resources = ApplicationResources.create(integration_settings)
    now = datetime.now(UTC)
    try:
        async with resources.database.sessions() as session:
            for age in (0, 10, 0):
                row = await enqueue_event(
                    session,
                    recipient_user_id=UUID(viewer),
                    event_type="server.updated",
                    occurred_at=now - timedelta(days=age),
                    data={},
                )
                row.published_at = now
            await session.commit()
            result = await RetentionService(session, integration_settings).cleanup()
            assert result.outbox_events == 0  # old domain time, freshly published
        async with resources.database.sessions() as session:
            row = await session.scalar(
                select(OutboxEvent).where(
                    OutboxEvent.recipient_user_id == UUID(viewer),
                    OutboxEvent.sequence == 2,
                )
            )
            assert row is not None
            await session.delete(row)
            await session.commit()
        replay = await load_replay(resources, UUID(viewer), after=0, limit=500)
        assert replay.resync_reason == "events_no_longer_retained"
        assert replay.events == []
        replay = await load_replay(resources, UUID(viewer), after=2, limit=500)
        assert [e.sequence for e in replay.events] == [3]
        # No allocation proportional to a potentially very large high-water mark.
        from orbitchat.db.models import EventSequence

        async with resources.database.sessions() as session:
            sequence = await session.get(EventSequence, UUID(viewer))
            assert sequence is not None
            sequence.last_sequence = 10**12
            await session.commit()
        replay = await load_replay(resources, UUID(viewer), after=3, limit=500)
        assert replay.resync_reason == "events_no_longer_retained"
    finally:
        await resources.close()


async def test_retention_batch_and_skip_locked_only_remove_prefix(
    api_client: TestClient, integration_settings: Settings
) -> None:
    _, viewer = _account(api_client, "viewer")
    database = Database(integration_settings)
    old = datetime.now(UTC) - timedelta(days=10)
    try:
        async with database.sessions() as session:
            for age in (0, 1):
                row = await enqueue_event(
                    session,
                    recipient_user_id=UUID(viewer),
                    event_type="server.updated",
                    occurred_at=old - timedelta(days=age),
                    data={},
                )
                row.published_at = old
            await session.commit()
        async with database.sessions() as locking:
            first = await locking.scalar(
                select(OutboxEvent)
                .where(
                    OutboxEvent.recipient_user_id == UUID(viewer),
                    OutboxEvent.sequence == 1,
                )
                .with_for_update()
            )
            assert first is not None
            async with database.sessions() as cleanup:
                assert (
                    await RetentionService(cleanup, integration_settings).cleanup(limit=1)
                ).outbox_events == 0
        async with database.sessions() as session:
            assert (
                await RetentionService(session, integration_settings).cleanup(limit=1)
            ).outbox_events == 1
            remaining = list(
                await session.scalars(
                    select(OutboxEvent.sequence).where(
                        OutboxEvent.recipient_user_id == UUID(viewer)
                    )
                )
            )
            assert remaining == [2]
    finally:
        await database.close()


async def test_large_replay_fetch_defers_projection_until_send(
    api_client: TestClient,
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from typing import Any, cast

    from sqlalchemy import event

    from orbitchat.db.models import EventSequence
    from orbitchat.realtime import gateway

    token, viewer = _account(api_client, "viewer")
    resources = ApplicationResources.create(integration_settings)
    statements: list[str] = []

    def count(_conn: Any, _cursor: Any, statement: str, *_args: Any) -> None:
        statements.append(statement)

    try:
        async with resources.database.sessions() as session:
            context = await authenticate_access_token(token, session, integration_settings)
            stream = await session.get(EventSequence, UUID(viewer))
            assert stream is not None
            cursor = stream.last_sequence
            stream.last_sequence = cursor + 500
            session.add_all(
                [
                    OutboxEvent(
                        recipient_user_id=UUID(viewer),
                        sequence=index,
                        event_type="message.updated",
                        occurred_at=datetime.now(UTC),
                        data={"message_id": str(UUID(int=1))},
                        publish_attempts=0,
                    )
                    for index in range(cursor + 1, cursor + 501)
                ]
            )
            await session.commit()
        projection = AsyncMock(wraps=project_event)
        monkeypatch.setattr(gateway, "project_event", projection)
        event.listen(resources.database.engine.sync_engine, "before_cursor_execute", count)
        replay = await load_replay(resources, UUID(viewer), after=cursor, limit=500)
        event.remove(resources.database.engine.sync_engine, "before_cursor_execute", count)
        assert replay.resync_reason is None and replay.current_sequence == cursor + 500
        assert [item.sequence for item in replay.events] == list(range(cursor + 1, cursor + 501))
        projection.assert_not_awaited()
        assert len(statements) == 1
        transport = AsyncMock()
        connection = RealtimeConnection(
            cast(Any, transport), resources, integration_settings, context, after=0
        )
        await connection._send_event(replay.events[0])
        projection.assert_awaited_once()
        assert transport.send_json.call_args.args[0]["type"] == "connection.heartbeat"
        assert transport.send_json.call_args.args[0]["sequence"] == cursor + 1
        assert transport.send_json.call_args.args[0]["data"] == {}
    finally:
        if event.contains(resources.database.engine.sync_engine, "before_cursor_execute", count):
            event.remove(resources.database.engine.sync_engine, "before_cursor_execute", count)
        await resources.close()
