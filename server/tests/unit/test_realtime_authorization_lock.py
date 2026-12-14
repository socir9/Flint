from __future__ import annotations

import asyncio
from collections.abc import AsyncGenerator
from contextlib import asynccontextmanager
from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

import pytest
from starlette.types import Message
from starlette.websockets import WebSocket

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.realtime import gateway
from orbitchat.realtime.gateway import RealtimeConnection
from orbitchat.realtime.schemas import RealtimeEvent


async def test_projection_waits_for_transport_serialization_lock(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    class Session:
        async def __aenter__(self) -> None:
            return None

        async def __aexit__(self, *args: Any) -> None:
            pass

    context = SimpleNamespace(user=SimpleNamespace(id=uuid7()))
    transport = AsyncMock()
    resources = SimpleNamespace(database=SimpleNamespace(sessions=Session))
    connection = RealtimeConnection(
        cast(Any, transport), cast(Any, resources), Settings(), cast(Any, context), after=0
    )
    checking = asyncio.Event()
    revoked = False

    async def project(*args: Any) -> RealtimeEvent:
        checking.set()
        event = args[-1]
        return (
            event.model_copy(update={"type": "connection.heartbeat", "data": {}})
            if revoked
            else event
        )

    monkeypatch.setattr(gateway, "project_event", project)
    event = RealtimeEvent(
        event_id=uuid7(),
        type="message.updated",
        sequence=1,
        occurred_at=datetime.now(UTC),
        data={"content": "secret"},
    )
    await connection.send_lock.acquire()
    sending = asyncio.create_task(connection._send_event(event))
    await asyncio.sleep(0)
    try:
        assert not checking.is_set()
        revoked = True
    finally:
        connection.send_lock.release()
        await sending
    assert transport.send_json.call_args.args[0]["data"] == {}


async def test_session_revocation_closes_while_an_event_is_being_projected(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    sent: list[Message] = []

    async def receive() -> Message:
        return {"type": "websocket.connect"}

    async def send(message: Message) -> None:
        sent.append(message)

    socket = WebSocket({"type": "websocket"}, receive, send)
    await socket.accept()
    projecting = asyncio.Event()
    resume_projection = asyncio.Event()

    @asynccontextmanager
    async def session() -> AsyncGenerator[None]:
        yield None

    async def project(*args: Any) -> RealtimeEvent:
        projecting.set()
        await resume_projection.wait()
        return args[-1]

    async def revoke(*args: Any) -> None:
        raise ApiError(401, "session_revoked", "Session ended")

    monkeypatch.setattr(gateway, "project_event", project)
    resources = SimpleNamespace(
        database=SimpleNamespace(sessions=session),
        session_checks=SimpleNamespace(check=revoke),
    )
    connection = RealtimeConnection(
        socket,
        cast(Any, resources),
        Settings(realtime_session_check_seconds=0.05),
        cast(Any, SimpleNamespace(user=SimpleNamespace(id=uuid7()), claims=object())),
        after=0,
    )
    event = RealtimeEvent(
        event_id=uuid7(),
        type="message.updated",
        sequence=1,
        occurred_at=datetime.now(UTC),
        data={"content": "fixture"},
    )
    sending = asyncio.create_task(connection._send_event(event))
    try:
        await asyncio.wait_for(projecting.wait(), timeout=1)
        await asyncio.wait_for(connection._session_guard(), timeout=1)
        assert sent[-1] == {"type": "websocket.close", "code": 4401, "reason": "session_revoked"}
    finally:
        resume_projection.set()
        await asyncio.wait_for(sending, timeout=1)
    assert [message["type"] for message in sent] == ["websocket.accept", "websocket.close"]
