from __future__ import annotations

import asyncio
import contextlib
from datetime import UTC, datetime

from sqlalchemy import select

from orbitchat.auth.security import AccessClaims
from orbitchat.auth.service import AuthContext
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ApiError
from orbitchat.db.models import AccountState, DeviceSession, User
from orbitchat.db.session import Database


def validate_claims_row(claims: AccessClaims, user: User, device: DeviceSession) -> AuthContext:
    now = datetime.now(UTC)
    if (
        user.id != claims.sub
        or device.id != claims.sid
        or device.user_id != user.id
        or user.state is not AccountState.ACTIVE
        or device.revoked_at is not None
        or device.expires_at <= now
        or (
            user.password_changed_at is not None
            and claims.iat < int(user.password_changed_at.timestamp())
        )
    ):
        raise ApiError(
            401,
            "authentication_required",
            "Authentication is required",
            headers={"WWW-Authenticate": "Bearer"},
        )
    return AuthContext(user=user, session=device, claims=claims)


class SessionCheckBatch:
    """Batch current-state reads over a 10 ms window, without caching authorization.

    Each check still reads PostgreSQL. No missed Redis notification can preserve
    a revoked session, and each connection retains its existing two-second guard.
    """

    def __init__(self, database: Database) -> None:
        self.database = database
        self.queue: asyncio.Queue[tuple[AccessClaims, asyncio.Future[None]]] = asyncio.Queue(
            maxsize=5000
        )
        self.pending: set[asyncio.Future[None]] = set()
        self.task: asyncio.Task[None] | None = None
        self.closed = False

    async def check(self, claims: AccessClaims) -> None:
        if self.closed:
            raise ApiError(503, "authentication_unavailable", "Authentication is unavailable")
        future: asyncio.Future[None] = asyncio.get_running_loop().create_future()
        try:
            self.queue.put_nowait((claims, future))
        except asyncio.QueueFull as exc:
            raise ApiError(503, "authentication_unavailable", "Authentication is busy") from exc
        self.pending.add(future)
        if self.task is None:
            self.task = asyncio.create_task(self._run(), name="orbitchat-session-check-batch")
        try:
            await future
        finally:
            self.pending.discard(future)

    async def _load(self, batch: list[tuple[AccessClaims, asyncio.Future[None]]]) -> None:
        ids = {claims.sid for claims, future in batch if not future.done()}
        if not ids:
            return
        async with self.database.sessions() as session:
            rows = (
                await session.execute(
                    select(User, DeviceSession)
                    .join(DeviceSession, DeviceSession.user_id == User.id)
                    .where(DeviceSession.id.in_(ids))
                )
            ).all()
        current = {device.id: (user, device) for user, device in rows}
        for claims, future in batch:
            if future.done():
                continue
            try:
                row = current.get(claims.sid)
                if row is None:
                    raise ApiError(401, "authentication_required", "Authentication is required")
                validate_claims_row(claims, *row)
            except ApiError as exc:
                future.set_exception(exc)
            else:
                future.set_result(None)

    async def _run(self) -> None:
        while True:
            batch = [await self.queue.get()]
            await asyncio.sleep(0.01)
            while not self.queue.empty() and len(batch) < 1000:
                batch.append(self.queue.get_nowait())
            reading = asyncio.create_task(self._load(batch))
            try:
                await asyncio.shield(reading)
            except asyncio.CancelledError:
                with contextlib.suppress(Exception):
                    await finish_owned_task(reading)
                raise
            except Exception:
                for _, future in batch:
                    if not future.done():
                        future.set_exception(
                            ApiError(
                                503, "authentication_unavailable", "Authentication is unavailable"
                            )
                        )

    async def close(self) -> None:
        self.closed = True
        if self.task is not None:
            self.task.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await self.task
        for future in self.pending:
            if not future.done():
                future.set_exception(
                    ApiError(503, "authentication_unavailable", "Authentication is unavailable")
                )
