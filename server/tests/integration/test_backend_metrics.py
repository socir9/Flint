from contextlib import AsyncExitStack

import pytest
from sqlalchemy import text
from sqlalchemy.exc import DBAPIError
from sqlalchemy.exc import TimeoutError as PoolTimeoutError

from orbitchat.config import Settings
from orbitchat.core.metrics import HttpMetrics
from orbitchat.db.session import Database

pytestmark = pytest.mark.integration


async def test_sql_error_and_pool_timeout_metrics_are_bounded(
    integration_settings: Settings,
) -> None:
    settings = integration_settings.model_copy(
        update={"database_pool_size": 1, "database_pool_timeout_seconds": 0.05}
    )
    metrics = HttpMetrics()
    db = Database(settings, metrics)
    try:
        async with db.sessions() as session:
            await session.execute(text("SELECT 1"))
        async with db.sessions() as session:
            with pytest.raises(DBAPIError):
                await session.execute(text("SELECT 1 / 0"))
        async with AsyncExitStack() as stack:
            # SQLAlchemy's preserved default max_overflow is ten.
            for _ in range(11):
                session = await stack.enter_async_context(db.sessions())
                await session.execute(text("SELECT 1"))
            with pytest.raises(PoolTimeoutError):
                async with db.sessions() as session:
                    await session.execute(text("SELECT 1"))
        rendered = metrics.render_prometheus()
        assert "orbitchat_sql_query_errors_total 1.000000" in rendered
        assert "orbitchat_database_pool_timeouts_total 1.000000" in rendered
        assert "orbitchat_database_pool_connections_in_use 0.000000" in rendered
        assert "SELECT" not in rendered
        metrics.request_started()
        metrics.request_finished("unbounded-user-method", 200, 0.001)
        assert 'method="OTHER"' in metrics.render_prometheus()
    finally:
        await db.close()
