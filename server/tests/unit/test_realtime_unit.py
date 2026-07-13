from __future__ import annotations

from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

import pytest
from pydantic import ValidationError

from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.realtime import gateway
from orbitchat.realtime.gateway import RealtimeConnection, ReplayBatch
from orbitchat.realtime.schemas import ClientCommand, RealtimeEvent


def _event(sequence: int) -> RealtimeEvent:
    return RealtimeEvent(
        event_id=uuid7(),
        type="server.updated",
        sequence=sequence,
        occurred_at=datetime.now(UTC),
        data={},
    )


def _context() -> Any:
    return SimpleNamespace(user=SimpleNamespace(id=uuid7()))


def test_realtime_event_registry_and_command_validation() -> None:
    assert RealtimeEvent.model_validate_json(_event(1).model_dump_json()).sequence == 1
    with pytest.raises(ValidationError):
        RealtimeEvent(
            event_id=uuid7(),
            type="unregistered.event",
            sequence=1,
            occurred_at=datetime.now(UTC),
            data={},
        )
    assert ClientCommand(op="ack", sequence=3).sequence == 3
    with pytest.raises(ValidationError):
        ClientCommand(op="ack")
    with pytest.raises(ValidationError):
        ClientCommand(op="presence.update")
    with pytest.raises(ValidationError):
        ClientCommand(op="typing.start")
    with pytest.raises(ValidationError):
        ClientCommand(op="typing.start", channel_id=uuid7(), conversation_id=uuid7())
    assert ClientCommand(op="heartbeat").op == "heartbeat"
    assert ClientCommand(op="typing.stop", conversation_id=uuid7()).op == "typing.stop"


def test_bounded_outgoing_queue_marks_slow_consumer() -> None:
    connection = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test", realtime_queue_size=8),
        _context(),
        after=0,
    )
    for sequence in range(1, 9):
        assert connection._put_nowait(_event(sequence))
    assert not connection._put_nowait(_event(9))
    assert connection.slow_consumer.is_set()


async def test_sequence_duplicate_gap_recovery_and_resync(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    connection = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test"),
        _context(),
        after=2,
    )
    await connection._queue_event(_event(0))
    await connection._queue_event(_event(2))
    await connection._queue_event(_event(3))
    assert [connection.outgoing.get_nowait().sequence for _ in range(2)] == [0, 3]

    async def recover(*args: Any, **kwargs: Any) -> ReplayBatch:
        return ReplayBatch([_event(3), _event(4), _event(5)], current_sequence=5)

    monkeypatch.setattr(gateway, "load_replay", recover)
    await connection._queue_event(_event(5))
    assert [connection.outgoing.get_nowait().sequence for _ in range(2)] == [4, 5]
    assert connection.highest_queued_sequence == 5

    async def retained_gap(*args: Any, **kwargs: Any) -> ReplayBatch:
        return ReplayBatch([], current_sequence=9, resync_reason="events_no_longer_retained")

    monkeypatch.setattr(gateway, "load_replay", retained_gap)
    await connection._queue_event(_event(7))
    assert connection.slow_consumer.is_set()
    assert connection.resync_reason == "events_no_longer_retained"
    assert connection.resync_current_sequence == 9


async def test_sequence_rejects_noncontiguous_recovery_and_queue_overflow(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    async def noncontiguous(*args: Any, **kwargs: Any) -> ReplayBatch:
        return ReplayBatch([_event(2)], current_sequence=3)

    monkeypatch.setattr(gateway, "load_replay", noncontiguous)
    gap = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test"),
        _context(),
        after=0,
    )
    await gap._queue_event(_event(3))
    assert gap.slow_consumer.is_set()
    assert gap.resync_reason == "event_sequence_gap"

    async def incomplete(*args: Any, **kwargs: Any) -> ReplayBatch:
        return ReplayBatch([_event(1)], current_sequence=2)

    monkeypatch.setattr(gateway, "load_replay", incomplete)
    incomplete_gap = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test"),
        _context(),
        after=0,
    )
    await incomplete_gap._queue_event(_event(2))
    assert incomplete_gap.slow_consumer.is_set()
    assert incomplete_gap.resync_reason == "event_sequence_gap"

    full = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test", realtime_queue_size=8),
        _context(),
        after=0,
    )
    for _ in range(8):
        await full._queue_event(_event(0))
    await full._queue_event(_event(1))
    assert full.slow_consumer.is_set()
    assert full.highest_queued_sequence == 0

    async def recovery_for_full_queue(*args: Any, **kwargs: Any) -> ReplayBatch:
        return ReplayBatch([_event(1), _event(2)], current_sequence=2)

    monkeypatch.setattr(gateway, "load_replay", recovery_for_full_queue)
    recovered_full = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test", realtime_queue_size=8),
        _context(),
        after=0,
    )
    for _ in range(8):
        await recovered_full._queue_event(_event(0))
    await recovered_full._queue_event(_event(2))
    assert recovered_full.slow_consumer.is_set()
    assert recovered_full.highest_queued_sequence == 0


async def test_connection_guard_distinguishes_resync_from_slow_consumer() -> None:
    resync_socket = AsyncMock()
    resync = RealtimeConnection(
        resync_socket,
        cast(Any, None),
        Settings(environment="test"),
        cast(Any, None),
        after=4,
    )
    resync.resync_reason = "event_sequence_gap"
    resync.resync_current_sequence = 9
    resync.slow_consumer.set()
    await resync._slow_consumer_guard()
    sent = resync_socket.send_json.await_args.args[0]
    assert sent["type"] == "connection.resync_required"
    assert sent["data"]["current_sequence"] == 9
    resync_socket.close.assert_awaited_once_with(code=4409, reason="resync_required")

    slow_socket = AsyncMock()
    slow = RealtimeConnection(
        slow_socket,
        cast(Any, None),
        Settings(environment="test"),
        cast(Any, None),
        after=0,
    )
    slow.slow_consumer.set()
    await slow._slow_consumer_guard()
    slow_socket.send_json.assert_not_awaited()
    slow_socket.close.assert_awaited_once_with(code=4408, reason="slow_consumer")
