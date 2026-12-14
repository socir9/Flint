from __future__ import annotations

import asyncio
import contextlib
import json
from dataclasses import dataclass
from datetime import UTC, datetime
from typing import Any, cast
from uuid import UUID

from anyio import CancelScope, ClosedResourceError, EndOfStream
from fastapi import APIRouter, WebSocket, WebSocketDisconnect
from pydantic import ValidationError
from sqlalchemy import and_, select

from orbitchat.api.dependencies import authenticate_access_token
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import EventSequence, OutboxEvent
from orbitchat.presence.service import PresenceService
from orbitchat.realtime.authorization import project_event
from orbitchat.realtime.publisher import outbox_event_envelope, user_event_channel
from orbitchat.realtime.schemas import (
    ClientCommand,
    PresenceStatus,
    RealtimeError,
    RealtimeEvent,
)
from orbitchat.resources import ApplicationResources
from orbitchat.typing.service import TypingService, TypingTarget

router = APIRouter()
REALTIME_SUBPROTOCOL = "orbitchat.v1"
REALTIME_TOKEN_PROTOCOL_PREFIX = "orbitchat.token."


@dataclass(frozen=True, slots=True)
class ReplayBatch:
    events: list[RealtimeEvent]
    current_sequence: int
    resync_reason: str | None = None


async def load_replay(
    resources: ApplicationResources,
    user_id: UUID,
    *,
    after: int,
    limit: int,
) -> ReplayBatch:
    async with resources.database.sessions() as session:
        # One statement sees one MVCC snapshot for high-water and retained rows,
        # even when enqueue/retention commits during reconnect.
        pairs = (
            await session.execute(
                select(EventSequence.last_sequence, OutboxEvent)
                .outerjoin(
                    OutboxEvent,
                    and_(
                        OutboxEvent.recipient_user_id == EventSequence.user_id,
                        OutboxEvent.sequence > after,
                        OutboxEvent.sequence <= EventSequence.last_sequence,
                    ),
                )
                .where(EventSequence.user_id == user_id)
                .order_by(OutboxEvent.sequence)
                .limit(limit + 1)
            )
        ).all()
        current_sequence = int(pairs[0][0]) if pairs else 0
        if after > current_sequence:
            return ReplayBatch([], current_sequence, "cursor_ahead_of_stream")
        rows = [row for _, row in pairs if row is not None]
        if len(rows) > limit:
            return ReplayBatch([], current_sequence, "replay_limit_exceeded")
        if (
            any(row.sequence != after + offset for offset, row in enumerate(rows, 1))
            or (rows[-1].sequence if rows else after) != current_sequence
        ):
            return ReplayBatch([], current_sequence, "events_no_longer_retained")
        # Fetch immutable envelopes only. Authorization belongs to _send_event,
        # after the send lock, so replay neither holds the pool for per-event
        # checks nor duplicates checks against an already stale access snapshot.
        events = [outbox_event_envelope(event) for event in rows]
        return ReplayBatch(events, current_sequence)


class RealtimeConnection:
    def __init__(
        self,
        websocket: WebSocket,
        resources: ApplicationResources,
        settings: Settings,
        context: AuthContext,
        *,
        after: int,
        subprotocol: str | None = None,
    ) -> None:
        self.websocket = websocket
        self.resources = resources
        self.settings = settings
        self.context = context
        self.connection_id = uuid7()
        self.after = after
        self.subprotocol = subprotocol
        self.outgoing: asyncio.Queue[RealtimeEvent] = asyncio.Queue(
            maxsize=settings.realtime_queue_size
        )
        self.subscription_ready = asyncio.Event()
        self.initial_replay_done = asyncio.Event()
        self.slow_consumer = asyncio.Event()
        self.resync_reason: str | None = None
        self.resync_current_sequence = after
        self.highest_queued_sequence = after
        self.last_sent_sequence = after
        self.last_acknowledged_sequence = after
        self.typing_timers: dict[str, asyncio.Task[None]] = {}
        self.typing_targets: dict[str, TypingTarget] = {}
        self.send_lock = asyncio.Lock()
        self.transport_lock = asyncio.Lock()
        self.closed = False
        self.metrics = getattr(getattr(resources, "database", None), "metrics", None)

    async def run(self) -> None:
        await self.websocket.accept(subprotocol=self.subprotocol)
        if self.metrics is not None:
            self.metrics.increment("websocket_connections")
        subscriber = asyncio.create_task(self._redis_listener(), name="realtime-redis-listener")
        tasks: set[asyncio.Task[None]] = {subscriber}
        try:
            await asyncio.wait_for(self.subscription_ready.wait(), timeout=5)
            replay = await load_replay(
                self.resources,
                self.context.user.id,
                after=self.after,
                limit=self.settings.realtime_replay_limit,
            )
            if replay.resync_reason is not None:
                await self._close(
                    code=4409,
                    reason="resync_required",
                    payload=self._control_event(
                        "connection.resync_required",
                        {
                            "reason": replay.resync_reason,
                            "current_sequence": replay.current_sequence,
                        },
                    ).model_dump(mode="json"),
                )
                return
            # A ready frame is a lifecycle barrier: after clients observe it they
            # may immediately disconnect or reconnect. Finish database-backed
            # initialization first so transport cancellation cannot interrupt a
            # pool checkout that is still establishing the connection.
            await self._set_initial_presence()
            await self._send_json(
                self._control_event(
                    "connection.ready",
                    {
                        "user_id": str(self.context.user.id),
                        "session_id": str(self.context.session.id),
                        "current_sequence": replay.current_sequence,
                        "heartbeat_interval_seconds": self.settings.realtime_heartbeat_seconds,
                        "idle_timeout_seconds": self.settings.realtime_idle_timeout_seconds,
                    },
                ).model_dump(mode="json")
            )
            for event in replay.events:
                await self._send_event(event)
                self.highest_queued_sequence = event.sequence
                self.last_sent_sequence = event.sequence
            self.initial_replay_done.set()

            tasks = {
                subscriber,
                asyncio.create_task(self._sender(), name="realtime-sender"),
                asyncio.create_task(self._receiver(), name="realtime-receiver"),
                asyncio.create_task(self._heartbeat_sender(), name="realtime-heartbeat"),
                asyncio.create_task(self._slow_consumer_guard(), name="realtime-backpressure"),
                asyncio.create_task(self._token_expiry_guard(), name="realtime-token-expiry"),
                asyncio.create_task(self._session_guard(), name="realtime-session-revocation"),
            }
            done, pending = await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
            for task in pending:
                task.cancel()
            # Always let cancelled workers unwind before propagating a terminal error.
            # A worker can be inside an async SQLAlchemy context manager when the
            # WebSocket closes, so raising first would leave its checked-out
            # connection to be reclaimed by the garbage collector.
            await asyncio.gather(*pending, return_exceptions=True)
            terminal_error: BaseException | None = None
            for task in done:
                if not task.cancelled():
                    exception = task.exception()
                    if exception is not None and not isinstance(
                        exception, (WebSocketDisconnect, ClosedResourceError, EndOfStream)
                    ):
                        terminal_error = terminal_error or exception
            if terminal_error is not None:
                raise terminal_error
        finally:
            # ASGI servers and Starlette's test transport cancel the connection
            # scope immediately after delivering websocket.disconnect. Shield the
            # teardown so sessions opened by typing/presence workers can return
            # their connections before the endpoint exits.
            with CancelScope(shield=True):
                self.initial_replay_done.set()
                # The transport may cancel run() as soon as a guard sends close,
                # before asyncio.wait resumes. Always own and unwind every worker.
                for task in tasks:
                    if not task.done():
                        task.cancel()
                await asyncio.gather(*tasks, return_exceptions=True)
                await self._cleanup()
                if self.metrics is not None:
                    self.metrics.increment("websocket_connections", -1)

    def _control_event(self, event_type: str, data: dict[str, Any]) -> RealtimeEvent:
        return RealtimeEvent(
            event_id=uuid7(),
            type=event_type,
            sequence=0,
            occurred_at=datetime.now(UTC),
            data=data,
        )

    async def _send_json(self, payload: dict[str, Any]) -> None:
        async with self.send_lock:
            await self._write_frame(payload)

    async def _send_event(self, event: RealtimeEvent) -> bool:
        async with self.send_lock:
            if self.closed:
                return False
            async with self.resources.database.sessions() as session:
                projected = await project_event(session, self.context.user.id, event)
            return await self._write_frame(projected.model_dump(mode="json"))

    async def _write_frame(self, payload: dict[str, Any]) -> bool:
        async with self.transport_lock:
            if self.closed:
                return False
            await self.websocket.send_json(payload)
            return True

    async def _close(
        self, *, code: int, reason: str, payload: dict[str, Any] | None = None
    ) -> None:
        # Revocation must be able to close while an event is being projected in SQL.
        # Only the actual ASGI writes share a lock with the terminal frame.
        async with self.transport_lock:
            if self.closed:
                return
            self.closed = True
            if payload is not None:
                await self.websocket.send_json(payload)
            await self.websocket.close(code=code, reason=reason)

    async def _redis_listener(self) -> None:
        async for message in self.resources.redis.subscribe(
            user_event_channel(self.context.user.id), ready=self.subscription_ready
        ):
            await self.initial_replay_done.wait()
            try:
                event = RealtimeEvent.model_validate_json(str(message["data"]))
            except (KeyError, ValidationError, json.JSONDecodeError):
                continue
            await self._queue_event(event)

    async def _queue_event(self, event: RealtimeEvent) -> None:
        if event.sequence > 0:
            if event.sequence <= self.highest_queued_sequence:
                return
            if event.sequence > self.highest_queued_sequence + 1:
                replay = await load_replay(
                    self.resources,
                    self.context.user.id,
                    after=self.highest_queued_sequence,
                    limit=self.settings.realtime_replay_limit,
                )
                if replay.resync_reason is not None:
                    self.resync_reason = replay.resync_reason
                    self.resync_current_sequence = replay.current_sequence
                    self.slow_consumer.set()
                    return
                for recovered in replay.events:
                    if recovered.sequence <= self.highest_queued_sequence:
                        continue
                    if recovered.sequence != self.highest_queued_sequence + 1:
                        self.resync_reason = "event_sequence_gap"
                        self.resync_current_sequence = replay.current_sequence
                        self.slow_consumer.set()
                        return
                    if not self._put_nowait(recovered):
                        return
                    self.highest_queued_sequence = recovered.sequence
                if self.highest_queued_sequence < event.sequence:
                    self.resync_reason = "event_sequence_gap"
                    self.resync_current_sequence = replay.current_sequence
                    self.slow_consumer.set()
                return
            if not self._put_nowait(event):
                return
            self.highest_queued_sequence = event.sequence
            return
        self._put_nowait(event)

    def _put_nowait(self, event: RealtimeEvent) -> bool:
        try:
            self.outgoing.put_nowait(event)
        except asyncio.QueueFull:
            if self.metrics is not None:
                self.metrics.increment("websocket_slow_consumers_total")
            self.slow_consumer.set()
            return False
        return True

    async def _sender(self) -> None:
        while True:
            event = await self.outgoing.get()
            if await self._send_event(event) and event.sequence > 0:
                self.last_sent_sequence = event.sequence

    async def _receiver(self) -> None:
        while True:
            try:
                payload = await asyncio.wait_for(
                    self.websocket.receive_json(),
                    timeout=self.settings.realtime_idle_timeout_seconds,
                )
            except TimeoutError:
                await self._close(code=4408, reason="idle_timeout")
                return
            except (WebSocketDisconnect, ClosedResourceError, EndOfStream):
                return
            except json.JSONDecodeError:
                await self._send_error("invalid_json", "Realtime command must be valid JSON")
                continue
            try:
                command = ClientCommand.model_validate(payload)
            except ValidationError as exc:
                request_id: str | None = None
                if isinstance(payload, dict):
                    candidate = cast(dict[str, object], payload).get("request_id")
                    if isinstance(candidate, str) and len(candidate) <= 128:
                        request_id = candidate
                await self._send_error(
                    "invalid_command",
                    "Realtime command is invalid",
                    {"errors": exc.errors(include_input=False, include_context=False)},
                    request_id=request_id,
                )
                continue
            await self._handle_command(command)

    async def _handle_command(self, command: ClientCommand) -> None:
        if command.op == "ack":
            sequence = cast(int, command.sequence)
            if sequence > self.last_sent_sequence:
                await self._send_error(
                    "invalid_ack",
                    "Cannot acknowledge an unseen sequence",
                    request_id=command.request_id,
                )
                return
            self.last_acknowledged_sequence = max(self.last_acknowledged_sequence, sequence)
            return
        if command.op == "heartbeat":
            async with self.resources.database.sessions() as session:
                await PresenceService(
                    session, self.resources.redis, self.settings, connection_id=self.connection_id
                ).heartbeat(self.context)
            return
        if command.op == "presence.update":
            status = cast(PresenceStatus, command.status)
            if status is PresenceStatus.OFFLINE:
                await self._send_error(
                    "invalid_presence",
                    "Offline is derived from disconnect",
                    request_id=command.request_id,
                )
                return
            async with self.resources.database.sessions() as session:
                await PresenceService(
                    session, self.resources.redis, self.settings, connection_id=self.connection_id
                ).set(self.context, status)
            return
        if command.op == "typing.start":
            await self._typing_start(command)
            return
        # ClientCommand's Literal exhausts the remaining operation as typing.stop.
        await self._typing_stop(command)

    async def _typing_start(self, command: ClientCommand) -> None:
        async with self.resources.database.sessions() as session:
            service = TypingService(session, self.resources.redis, self.settings)
            try:
                target = await service.target(
                    self.context,
                    channel_id=command.channel_id,
                    conversation_id=command.conversation_id,
                )
            except ApiError as exc:
                await self._send_error(exc.code, exc.message, request_id=command.request_id)
                return
            await service.start(self.context, target)
        old_timer = self.typing_timers.pop(target.key, None)
        if old_timer is not None:
            old_timer.cancel()
            await asyncio.gather(old_timer, return_exceptions=True)
        self.typing_targets[target.key] = target
        self.typing_timers[target.key] = asyncio.create_task(
            self._typing_timeout(target.key), name=f"typing-timeout-{target.key}"
        )

    async def _typing_stop(self, command: ClientCommand) -> None:
        async with self.resources.database.sessions() as session:
            service = TypingService(session, self.resources.redis, self.settings)
            try:
                target = await service.target(
                    self.context,
                    channel_id=command.channel_id,
                    conversation_id=command.conversation_id,
                )
            except ApiError as exc:
                await self._send_error(exc.code, exc.message, request_id=command.request_id)
                return
            await service.stop(self.context, target)
        timer = self.typing_timers.pop(target.key, None)
        if timer is not None:
            timer.cancel()
        self.typing_targets.pop(target.key, None)

    async def _typing_timeout(self, target_key: str) -> None:
        try:
            await asyncio.sleep(self.settings.typing_timeout_seconds)
            target = self.typing_targets.get(target_key)
            if target is None:
                return
            async with self.resources.database.sessions() as session:
                service = TypingService(session, self.resources.redis, self.settings)
                try:
                    refreshed = await service.target(
                        self.context,
                        channel_id=target.channel_id,
                        conversation_id=target.conversation_id,
                    )
                except ApiError:
                    return
                await service.stop(self.context, refreshed)
        finally:
            if self.typing_timers.get(target_key) is asyncio.current_task():
                self.typing_timers.pop(target_key, None)
                self.typing_targets.pop(target_key, None)

    async def _heartbeat_sender(self) -> None:
        while True:
            await asyncio.sleep(self.settings.realtime_heartbeat_seconds)
            await self._queue_event(
                self._control_event(
                    "connection.heartbeat",
                    {"server_time": datetime.now(UTC).isoformat()},
                )
            )

    async def _slow_consumer_guard(self) -> None:
        await self.slow_consumer.wait()
        if self.resync_reason is not None:
            if self.metrics is not None:
                self.metrics.increment("websocket_resync_total")
            await self._close(
                code=4409,
                reason="resync_required",
                payload=self._control_event(
                    "connection.resync_required",
                    {
                        "reason": self.resync_reason,
                        "current_sequence": self.resync_current_sequence,
                    },
                ).model_dump(mode="json"),
            )
            return
        await self._close(code=4408, reason="slow_consumer")

    async def _token_expiry_guard(self) -> None:
        delay = max(0.0, self.context.claims.exp - datetime.now(UTC).timestamp())
        await asyncio.sleep(delay)
        error = RealtimeError(
            code="token_expired", message="Access token expired", request_id=str(uuid7())
        )
        await self._close(
            code=4401,
            reason="token_expired",
            payload=error.model_dump(mode="json", exclude_none=True),
        )

    async def _session_guard(self) -> None:
        while True:
            await asyncio.sleep(self.settings.realtime_session_check_seconds)
            checking = asyncio.create_task(self._check_session(), name="realtime-session-check")
            try:
                await asyncio.shield(checking)
            except asyncio.CancelledError:
                # Cancellation during pool checkout can strand a newly established
                # asyncpg connection. Let the owned check close its session first.
                with contextlib.suppress(Exception):
                    await finish_owned_task(checking)
                raise
            except ApiError:
                await self._close(code=4401, reason="session_revoked")
                return
            except Exception:
                # Database outages must not prolong access after a possible revocation.
                await self._close(code=1013, reason="authentication_unavailable")
                return

    async def _check_session(self) -> None:
        await self.resources.session_checks.check(self.context.claims)

    async def _send_error(
        self,
        code: str,
        message: str,
        details: dict[str, Any] | None = None,
        *,
        request_id: str | None = None,
    ) -> None:
        error = RealtimeError(
            code=code,
            message=message,
            request_id=request_id or str(uuid7()),
            details=details,
        )
        await self._send_json(error.model_dump(mode="json", exclude_none=True))

    async def _set_initial_presence(self) -> None:
        async with self.resources.database.sessions() as session:
            await PresenceService(
                session, self.resources.redis, self.settings, connection_id=self.connection_id
            ).set(self.context, PresenceStatus.ONLINE)

    async def _cleanup(self) -> None:
        targets = list(self.typing_targets.values())
        timers = list(self.typing_timers.values())
        for timer in timers:
            timer.cancel()
        await asyncio.gather(*timers, return_exceptions=True)
        for target in targets:
            async with self.resources.database.sessions() as session:
                service = TypingService(session, self.resources.redis, self.settings)
                with contextlib.suppress(ApiError):
                    refreshed = await service.target(
                        self.context,
                        channel_id=target.channel_id,
                        conversation_id=target.conversation_id,
                    )
                    await service.stop(self.context, refreshed)
        async with self.resources.database.sessions() as session:
            await PresenceService(
                session, self.resources.redis, self.settings, connection_id=self.connection_id
            ).disconnect(self.context)


@router.websocket("/realtime", name="realtime")
async def realtime_endpoint(websocket: WebSocket) -> None:
    resources = cast(ApplicationResources, websocket.app.state.resources)
    settings = cast(Settings, websocket.app.state.settings)
    authorization = websocket.headers.get("authorization", "")
    scheme, _, header_token = authorization.partition(" ")
    offered_protocols = [
        value.strip()
        for value in websocket.headers.get("sec-websocket-protocol", "").split(",")
        if value.strip()
    ]
    token_protocol = next(
        (value for value in offered_protocols if value.startswith(REALTIME_TOKEN_PROTOCOL_PREFIX)),
        None,
    )
    subprotocol_token = (
        token_protocol.removeprefix(REALTIME_TOKEN_PROTOCOL_PREFIX) if token_protocol else ""
    )
    token = header_token if scheme.casefold() == "bearer" else subprotocol_token
    accepted_subprotocol = REALTIME_SUBPROTOCOL if subprotocol_token else None
    if subprotocol_token and REALTIME_SUBPROTOCOL not in offered_protocols:
        await websocket.close(code=4406, reason="unsupported_protocol")
        return
    if not token:
        await websocket.close(code=4401, reason="authentication_required")
        return
    try:
        after = int(websocket.query_params.get("after", "0"))
        if after < 0:
            raise ValueError
    except ValueError:
        await websocket.close(code=4400, reason="invalid_cursor")
        return
    async with resources.database.sessions() as session:
        try:
            context = await authenticate_access_token(token, session, settings)
        except ApiError:
            await websocket.close(code=4401, reason="authentication_failed")
            return
    connection = RealtimeConnection(
        websocket,
        resources,
        settings,
        context,
        after=after,
        subprotocol=accepted_subprotocol,
    )
    with contextlib.suppress(
        asyncio.CancelledError,
        WebSocketDisconnect,
        ClosedResourceError,
        EndOfStream,
    ):
        await connection.run()
