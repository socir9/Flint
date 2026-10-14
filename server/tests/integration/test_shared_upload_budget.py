from datetime import UTC, datetime, timedelta

import pytest

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import UploadResourceLease
from orbitchat.db.session import Database
from orbitchat.uploads.budget import SharedSpoolBudget

pytestmark = pytest.mark.integration


async def test_multi_instance_spool_budget_expiry_and_finally(
    integration_settings: Settings,
) -> None:
    settings = integration_settings.model_copy(
        update={"upload_spool_max_concurrent": 2, "upload_spool_max_bytes": 100}
    )
    first, second = Database(settings), Database(settings)
    a, b = SharedSpoolBudget(first, settings), SharedSpoolBudget(second, settings)
    try:
        token = await a.acquire(60)
        with pytest.raises(ApiError) as error:
            await b.acquire(50)
        assert error.value.status_code == 503
        token2 = await b.acquire(40)
        with pytest.raises(ApiError):
            await a.acquire(0)
        await a.release(token)
        await b.release(token2)
        token = await a.acquire(100)
        async with first.sessions() as session:
            lease = await session.get(UploadResourceLease, token)
            assert lease is not None
            lease.expires_at = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
        token2 = await b.acquire(100)
        with pytest.raises(ApiError):
            await a.renew(token)
        await b.release(token2)

        async def failure() -> None:
            raise ValueError("owned test work failed")

        with pytest.raises(ValueError):
            await a.run(100, failure)
        token = await b.acquire(100)
        await b.release(token)
    finally:
        await first.close()
        await second.close()
