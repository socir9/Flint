from __future__ import annotations

import asyncio
import shutil
import tempfile
from collections.abc import Awaitable, Callable
from datetime import datetime, timedelta
from typing import TypeVar
from uuid import UUID

from sqlalchemy import delete, func, select, text

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import UploadResourceLease
from orbitchat.db.session import Database

T = TypeVar("T")


class SharedSpoolBudget:
    """Short SQL leases share legacy spool admission across every API process."""

    def __init__(self, database: Database, settings: Settings) -> None:
        self.database = database
        self.settings = settings

    async def acquire(self, size: int) -> UUID:
        async with self.database.sessions() as session, session.begin():
            await session.execute(text("SELECT pg_advisory_xact_lock(741369853)"))
            now = await session.scalar(select(func.clock_timestamp()))
            assert isinstance(now, datetime)
            await session.execute(
                delete(UploadResourceLease).where(UploadResourceLease.expires_at <= now)
            )
            count, reserved = (
                await session.execute(
                    select(
                        func.count(), func.coalesce(func.sum(UploadResourceLease.reserved_bytes), 0)
                    )
                )
            ).one()
            if count >= self.settings.upload_spool_max_concurrent or (
                self.settings.upload_spool_max_bytes
                and reserved + size > self.settings.upload_spool_max_bytes
            ):
                raise ApiError(
                    503,
                    "upload_capacity_exhausted",
                    "Upload verification capacity is busy",
                    headers={"Retry-After": "5"},
                )
            try:
                free = shutil.disk_usage(
                    self.settings.upload_spool_directory or tempfile.gettempdir()
                ).free
            except OSError as exc:
                raise ApiError(503, "storage_unavailable", "Upload spool is unavailable") from exc
            if free - reserved - size < self.settings.upload_spool_min_free_bytes:
                raise ApiError(
                    503,
                    "upload_capacity_exhausted",
                    "Spool free-space reservation is busy",
                    headers={"Retry-After": "5"},
                )
            token = uuid7()
            session.add(
                UploadResourceLease(
                    token=token, reserved_bytes=size, expires_at=now + timedelta(seconds=90)
                )
            )
            return token

    async def release(self, token: UUID) -> None:
        async with self.database.sessions() as session, session.begin():
            await session.execute(
                delete(UploadResourceLease).where(UploadResourceLease.token == token)
            )

    async def renew(self, token: UUID) -> None:
        async with self.database.sessions() as session, session.begin():
            lease = await session.get(UploadResourceLease, token, with_for_update=True)
            now = await session.scalar(select(func.clock_timestamp()))
            assert isinstance(now, datetime)
            if lease is None or lease.expires_at <= now:
                raise ApiError(
                    503, "upload_capacity_lost", "Upload verification capacity lease expired"
                )
            lease.expires_at = now + timedelta(seconds=90)

    async def run(self, size: int, work: Callable[[], Awaitable[T]]) -> T:
        # The caller creates work only after acquire succeeds to avoid leaked coroutines.
        token = await self.acquire(size)

        async def heartbeat() -> None:
            while True:
                await asyncio.sleep(15)
                await self.renew(token)

        task = asyncio.ensure_future(work())
        renewal = asyncio.create_task(heartbeat())
        try:
            done, _ = await asyncio.wait({task, renewal}, return_when=asyncio.FIRST_COMPLETED)
            for completed in done:
                await completed
            return task.result()
        finally:
            task.cancel()
            renewal.cancel()
            await asyncio.gather(task, renewal, return_exceptions=True)
            await self.release(token)
