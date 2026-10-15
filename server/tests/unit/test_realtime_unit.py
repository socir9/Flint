from __future__ import annotations

import asyncio
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager
from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

import pytest
from pydantic import ValidationError

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.realtime import gateway
from orbitchat.realtime.gateway import RealtimeConnection, ReplayBatch
from orbitchat.realtime.schemas import ClientCommand, RealtimeEvent
from orbitchat.typing.service import TypingTarget


def _event(sequence: int) -> RealtimeEvent:
    return RealtimeEvent(
        event_id=uuid7(),
        type="server.updated",
        sequence=sequence,
        occurred_at=datetime.now(UTC),
        data={},
    )


def _context() -> Any:
    return SimpleNamespace(
        user=SimpleNamespace(id=uuid7()),
        session=SimpleNamespace(id=uuid7()),
        claims=SimpleNamespace(exp=int(datetime.now(UTC).timestamp()) + 3600),
    )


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


class SessionDatabase:
    @asynccontextmanager
    async def sessions(self) -> AsyncIterator[object]:
        yield object()


def _resources(*, redis: object = None) -> Any:
    return SimpleNamespace(database=SessionDatabase(), redis=redis)


async def test_redis_listener_discards_malformed_frames_and_queues_valid_event() -> None:
    valid = _event(1)

    class RedisStream:
        async def subscribe(
            self, _channel: str, *, ready: Any = None
        ) -> AsyncIterator[dict[str, str]]:
            if ready is not None:
                ready.set()
            yield {"wrong": "shape"}
            yield {"data": "not-json"}
            yield {"data": valid.model_dump_json()}

    connection = RealtimeConnection(
        cast(Any, None),
        _resources(redis=RedisStream()),
        Settings(environment="test"),
        _context(),
        after=0,
    )
    connection.initial_replay_done.set()

    await connection._redis_listener()

    assert connection.outgoing.qsize() == 1
    queued = connection.outgoing.get_nowait()
    assert queued.event_id == valid.event_id
    assert queued.sequence == 1


async def test_connection_worker_failure_cancels_peers_and_propagates(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    socket = AsyncMock()
    connection = RealtimeConnection(
        socket,
        _resources(redis=object()),
        Settings(environment="test"),
        _context(),
        after=0,
    )

    async def replay(*_args: Any, **_kwargs: Any) -> ReplayBatch:
        return ReplayBatch([], current_sequence=0)

    async def subscriber() -> None:
        connection.subscription_ready.set()
        await asyncio.Event().wait()

    async def fail_sender() -> None:
        raise RuntimeError("deterministic sender failure")

    async def cancel_receiver() -> None:
        raise asyncio.CancelledError

    async def wait_forever() -> None:
        await asyncio.Event().wait()

    async def terminal_wait(
        tasks: set[asyncio.Task[None]], *, return_when: object
    ) -> tuple[set[asyncio.Task[None]], set[asyncio.Task[None]]]:
        assert return_when is asyncio.FIRST_COMPLETED
        done = {
            task for task in tasks if task.get_name() in {"realtime-sender", "realtime-receiver"}
        }
        await asyncio.gather(*done, return_exceptions=True)
        return done, tasks - done

    monkeypatch.setattr(gateway, "load_replay", replay)
    monkeypatch.setattr(connection, "_redis_listener", subscriber)
    monkeypatch.setattr(connection, "_sender", fail_sender)
    monkeypatch.setattr(connection, "_receiver", cancel_receiver)
    monkeypatch.setattr(connection, "_heartbeat_sender", wait_forever)
    monkeypatch.setattr(connection, "_slow_consumer_guard", wait_forever)
    monkeypatch.setattr(gateway.asyncio, "wait", terminal_wait)
    initial_presence = AsyncMock()
    cleanup = AsyncMock()
    monkeypatch.setattr(connection, "_set_initial_presence", initial_presence)
    monkeypatch.setattr(connection, "_cleanup", cleanup)

    with pytest.raises(RuntimeError, match="deterministic sender failure"):
        await connection.run()

    socket.accept.assert_awaited_once()
    initial_presence.assert_awaited_once()
    assert socket.send_json.await_args_list[0].args[0]["type"] == "connection.ready"
    cleanup.assert_awaited_once()


async def test_typing_timer_replacement_stop_errors_and_missing_timer(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import asyncio

    channel_id = uuid7()
    target = TypingTarget(
        key=f"c:{channel_id}",
        channel_id=channel_id,
        conversation_id=None,
        recipients=frozenset(),
    )
    calls: list[str] = []

    class SuccessfulTyping:
        def __init__(self, *_args: Any) -> None:
            pass

        async def target(self, *_args: Any, **_kwargs: Any) -> TypingTarget:
            return target

        async def start(self, *_args: Any) -> bool:
            calls.append("start")
            return True

        async def stop(self, *_args: Any) -> None:
            calls.append("stop")

    connection = RealtimeConnection(
        cast(Any, None),
        _resources(redis=object()),
        Settings(environment="test"),
        _context(),
        after=0,
    )
    monkeypatch.setattr(gateway, "TypingService", SuccessfulTyping)
    old_timer = asyncio.create_task(asyncio.Event().wait())
    connection.typing_timers[target.key] = old_timer

    await connection._typing_start(ClientCommand(op="typing.start", channel_id=channel_id))
    await asyncio.gather(old_timer, return_exceptions=True)
    assert old_timer.cancelled()
    assert calls == ["start"]
    replacement = connection.typing_timers[target.key]
    assert replacement is not old_timer
    replacement.cancel()
    await asyncio.gather(replacement, return_exceptions=True)

    connection.typing_timers.clear()
    connection.typing_targets[target.key] = target
    await connection._typing_stop(ClientCommand(op="typing.stop", channel_id=channel_id))
    assert calls == ["start", "stop"]
    assert target.key not in connection.typing_targets

    class DeniedTyping(SuccessfulTyping):
        async def target(self, *_args: Any, **_kwargs: Any) -> TypingTarget:
            raise ApiError(403, "typing_denied", "Typing denied")

    monkeypatch.setattr(gateway, "TypingService", DeniedTyping)
    send_error = AsyncMock()
    monkeypatch.setattr(connection, "_send_error", send_error)
    await connection._typing_stop(ClientCommand(op="typing.stop", channel_id=channel_id))
    send_error.assert_awaited_once_with("typing_denied", "Typing denied", request_id=None)


async def test_token_expiry_sends_error_and_closes() -> None:
    socket = SimpleNamespace(send_json=AsyncMock(), close=AsyncMock())
    context = _context()
    context.claims.exp = int(datetime.now(UTC).timestamp())
    connection = RealtimeConnection(
        cast(Any, socket),
        cast(Any, None),
        Settings(environment="test"),
        context,
        after=0,
    )

    await connection._token_expiry_guard()

    assert socket.send_json.await_args.args[0]["code"] == "token_expired"
    socket.close.assert_awaited_once_with(code=4401, reason="token_expired")


async def test_typing_timeout_handles_removed_and_newly_unauthorized_targets(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    channel_id = uuid7()
    target = TypingTarget(
        key=f"c:{channel_id}",
        channel_id=channel_id,
        conversation_id=None,
        recipients=frozenset(),
    )
    connection = RealtimeConnection(
        cast(Any, None),
        _resources(redis=object()),
        Settings(environment="test"),
        _context(),
        after=0,
    )
    monkeypatch.setattr(gateway.asyncio, "sleep", AsyncMock())

    await connection._typing_timeout("missing-target")
    assert "missing-target" not in connection.typing_targets
    assert "missing-target" not in connection.typing_timers

    class DeniedTyping:
        def __init__(self, *_args: Any) -> None:
            pass

        async def target(self, *_args: Any, **_kwargs: Any) -> TypingTarget:
            raise ApiError(403, "typing_denied", "Typing denied")

        async def stop(self, *_args: Any) -> None:
            raise AssertionError("stop must not run after authorization is lost")

    monkeypatch.setattr(gateway, "TypingService", DeniedTyping)
    connection.typing_targets[target.key] = target
    task = asyncio.create_task(connection._typing_timeout(target.key))
    connection.typing_timers[target.key] = task
    await task
    assert target.key not in connection.typing_targets
    assert target.key not in connection.typing_timers


async def test_session_guard_cancellation_finishes_owned_database_check() -> None:
    import asyncio

    entered = asyncio.Event()
    release = asyncio.Event()
    finished = False
    connection = RealtimeConnection(
        cast(Any, None),
        cast(Any, None),
        Settings(realtime_session_check_seconds=0.05),
        _context(),
        after=0,
    )

    async def check() -> None:
        nonlocal finished
        entered.set()
        await release.wait()
        finished = True

    connection._check_session = check  # type: ignore[method-assign]
    task = asyncio.create_task(connection._session_guard())
    await asyncio.wait_for(entered.wait(), timeout=1)
    task.cancel()
    await asyncio.sleep(0)
    assert not task.done()
    release.set()
    with pytest.raises(asyncio.CancelledError):
        await task
    assert finished
