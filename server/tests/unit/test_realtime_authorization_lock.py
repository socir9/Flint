from __future__ import annotations

import asyncio
from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

import pytest

from orbitchat.config import Settings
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
