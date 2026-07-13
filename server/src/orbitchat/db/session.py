from __future__ import annotations

from typing import Any

from anyio import CancelScope
from sqlalchemy import text
from sqlalchemy.ext.asyncio import (
    AsyncEngine,
    AsyncSession,
    async_sessionmaker,
    create_async_engine,
)

from orbitchat.config import Settings


class CancellationSafeAsyncSession(AsyncSession):
    """Wait for connection return when an owning request task is cancelled."""

    async def __aexit__(self, type_: Any, value: Any, traceback: Any) -> None:
        # Starlette/AnyIO cancels WebSocket scopes through an AnyIO cancel
        # scope. SQLAlchemy's default creates an asyncio close task inside the
        # already-cancelled scope, so that task can be cancelled before asyncpg
        # returns its connection. Close directly inside an AnyIO shield.
        with CancelScope(shield=True):
            await self.close()


class Database:
    def __init__(self, settings: Settings) -> None:
        self.engine: AsyncEngine = create_async_engine(
            settings.database_url,
            pool_pre_ping=True,
            pool_size=settings.database_pool_size,
            pool_timeout=settings.database_pool_timeout_seconds,
        )
        self.sessions = async_sessionmaker(
            self.engine,
            class_=CancellationSafeAsyncSession,
            autoflush=False,
            expire_on_commit=False,
        )

    async def ping(self) -> None:
        async with self.engine.connect() as connection:
            await connection.execute(text("SELECT 1"))

    async def migration_revision(self) -> str | None:
        async with self.engine.connect() as connection:
            exists = await connection.scalar(
                text("SELECT to_regclass('public.alembic_version') IS NOT NULL")
            )
            if not exists:
                return None
            revision = await connection.scalar(text("SELECT version_num FROM alembic_version"))
            return str(revision) if revision is not None else None

    async def close(self) -> None:
        await self.engine.dispose()
