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
