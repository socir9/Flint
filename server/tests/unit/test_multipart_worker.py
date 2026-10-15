import asyncio
from typing import Any, cast

import pytest

from orbitchat.config import Settings
from orbitchat.uploads.worker import MultipartWorker


@pytest.mark.parametrize("operation", ["claim", "cleanup"])
async def test_worker_cancellation_finishes_owned_database_checkout(
    operation: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    worker = MultipartWorker(cast(Any, None), cast(Any, None), Settings(environment="test"))
    entered = asyncio.Event()
    release = asyncio.Event()
    returned = asyncio.Event()

    async def wait_checkout(*_args: Any, **_kwargs: Any) -> Any:
        entered.set()
        try:
            await release.wait()
            return None if operation == "claim" else 0
        finally:
            returned.set()

    monkeypatch.setattr(worker, "claim" if operation == "claim" else "_cleanup_once", wait_checkout)
    task = asyncio.create_task(worker.run_once() if operation == "claim" else worker.cleanup_once())
    await entered.wait()
    task.cancel()
    await asyncio.sleep(0.01)
    assert not task.done()
    release.set()
    with pytest.raises(asyncio.CancelledError):
        await task
    assert returned.is_set()


async def test_reader_pool_and_cleanup_progress_while_one_transfer_is_blocked() -> None:
    worker = MultipartWorker(
        cast(Any, None),
        cast(Any, None),
        Settings(environment="test", multipart_verification_concurrency=2),
    )
    blocked = asyncio.Event()
    release = asyncio.Event()
    small_completed = asyncio.Event()
    cleaned = asyncio.Event()
    readers = 0
    active = 0
    maximum = 0

    async def verify() -> bool:
        nonlocal readers, active, maximum
        readers += 1
        active += 1
        maximum = max(active, maximum)
        try:
            if readers == 1:
                blocked.set()
                await release.wait()
            else:
                small_completed.set()
            return False
        finally:
            active -= 1

    async def cleanup() -> int:
        cleaned.set()
        return 0

    worker.run_once = verify  # type: ignore[method-assign]
    worker.cleanup_once = cleanup  # type: ignore[method-assign]
    try:
        await worker.start()
        await asyncio.wait_for(blocked.wait(), 1)
        await asyncio.wait_for(small_completed.wait(), 1)
        await asyncio.wait_for(cleaned.wait(), 1)
        assert not release.is_set()
        assert readers == 2 and maximum <= 2
    finally:
        await worker.close()
    assert active == 0 and worker._task is None
