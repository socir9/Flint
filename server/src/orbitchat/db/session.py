from __future__ import annotations

import time
from typing import Any

from anyio import CancelScope
from sqlalchemy import event, text
from sqlalchemy.exc import TimeoutError as PoolTimeoutError
from sqlalchemy.ext.asyncio import (
    AsyncEngine,
    AsyncSession,
    async_sessionmaker,
    create_async_engine,
)

from orbitchat.config import Settings
from orbitchat.core.metrics import HttpMetrics


class CancellationSafeAsyncSession(AsyncSession):
    """Wait for connection return when an owning request task is cancelled."""

    async def __aexit__(self, type_: Any, value: Any, traceback: Any) -> None:
        metrics = self.info.get("metrics")
        if isinstance(value, PoolTimeoutError) and isinstance(metrics, HttpMetrics):
            metrics.increment("database_pool_timeouts_total")
        # Starlette/AnyIO cancels WebSocket scopes through an AnyIO cancel
        # scope. SQLAlchemy's default creates an asyncio close task inside the
        # already-cancelled scope, so that task can be cancelled before asyncpg
        # returns its connection. Close directly inside an AnyIO shield.
        with CancelScope(shield=True):
            await self.close()


class Database:
    def __init__(self, settings: Settings, metrics: HttpMetrics | None = None) -> None:
        self.metrics = metrics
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
            info={"metrics": metrics},
        )
        if metrics is not None:

            def before_query(connection: Any, *_args: Any) -> None:
                connection.info["orbitchat_query_started"] = time.perf_counter()

            def after_query(connection: Any, *_args: Any) -> None:
                started = connection.info.pop("orbitchat_query_started", None)
                metrics.increment("sql_queries_total")
                if started is not None:
                    metrics.increment(
                        "sql_query_duration_seconds_sum", time.perf_counter() - started
                    )

            def query_error(context: Any) -> None:
                metrics.increment("sql_query_errors_total")
                if context.connection is not None:
                    started = context.connection.info.pop("orbitchat_query_started", None)
                    if started is not None:
                        metrics.increment("sql_queries_total")
                        metrics.increment(
                            "sql_query_duration_seconds_sum", time.perf_counter() - started
                        )

            def checkout(*_args: Any) -> None:
                metrics.increment("database_pool_connections_in_use")

            def checkin(*_args: Any) -> None:
                metrics.increment("database_pool_connections_in_use", -1)

            event.listen(self.engine.sync_engine, "before_cursor_execute", before_query)
            event.listen(self.engine.sync_engine, "after_cursor_execute", after_query)
            event.listen(self.engine.sync_engine, "handle_error", query_error)
            event.listen(self.engine.sync_engine, "checkout", checkout)
            event.listen(self.engine.sync_engine, "checkin", checkin)

    async def ping(self) -> None:
        async with self.engine.connect() as connection:
            await connection.execute(text("SELECT 1"))

    async def migration_heads(self) -> frozenset[str]:
        async with self.engine.connect() as connection:
            exists = await connection.scalar(
                text("SELECT to_regclass('public.alembic_version') IS NOT NULL")
            )
            if not exists:
                return frozenset()
            rows = await connection.scalars(text("SELECT version_num FROM public.alembic_version"))
            return frozenset(str(version) for version in rows)

    async def close(self) -> None:
        await self.engine.dispose()
