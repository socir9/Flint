from __future__ import annotations

import asyncio
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

from fastapi import WebSocketDisconnect

from orbitchat.config import Settings
from orbitchat.realtime.gateway import RealtimeConnection


async def test_invalid_command_returns_json_and_receiver_continues() -> None:
    transport = AsyncMock()
    transport.receive_json.side_effect = [
        {"op": "ack"},
        {"op": "heartbeat"},
        WebSocketDisconnect(),
    ]
    connection = RealtimeConnection(
        cast(Any, transport), cast(Any, None), Settings(), cast(Any, None), after=0
    )
    handling = AsyncMock()
    connection._handle_command = handling  # type: ignore[method-assign]
    await connection._receiver()
    assert transport.send_json.call_args.args[0]["code"] == "invalid_command"
    assert "ctx" not in transport.send_json.call_args.args[0]["details"]["errors"][0]
    assert handling.call_args.args[0].op == "heartbeat"


async def test_old_typing_task_does_not_erase_replacement() -> None:
    connection = RealtimeConnection(
        cast(Any, None), cast(Any, None), Settings(), cast(Any, None), after=0
    )
    key = "replacement-target"
    old = asyncio.create_task(connection._typing_timeout(key))
    connection.typing_timers[key] = old
    await asyncio.sleep(0)
    old.cancel()
    new = asyncio.create_task(asyncio.sleep(60))
    target = cast(Any, SimpleNamespace())
    connection.typing_timers[key] = new
    connection.typing_targets[key] = target
    try:
        await asyncio.gather(old, return_exceptions=True)
        assert connection.typing_timers[key] is new
        assert connection.typing_targets[key] is target
    finally:
        new.cancel()
        await asyncio.gather(new, return_exceptions=True)
