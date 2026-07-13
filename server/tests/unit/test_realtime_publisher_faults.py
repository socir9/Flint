from __future__ import annotations

from typing import Any, cast

import pytest

from orbitchat.realtime.publisher import OutboxPublisher


async def test_outbox_publisher_start_is_idempotent_and_close_waits_for_worker(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    publisher = OutboxPublisher(cast(Any, None), cast(Any, None), poll_seconds=0.01)
    entered = False

    async def worker() -> None:
        nonlocal entered
        entered = True
        await publisher._stop.wait()

    monkeypatch.setattr(publisher, "_run", worker)
    await publisher.start()
    first_task = publisher._task
    await publisher.start()

    assert entered or first_task is not None
    assert publisher._task is first_task
    await publisher.close()
    assert publisher._task is None
    assert first_task is not None and first_task.done()


async def test_outbox_worker_logs_iteration_failure_and_stops_cleanly(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    publisher = OutboxPublisher(cast(Any, None), cast(Any, None), poll_seconds=0.01)
    calls = 0

    async def fail_once(**_kwargs: Any) -> int:
        nonlocal calls
        calls += 1
        publisher._stop.set()
        raise ConnectionError("deterministic discovery failure")

    monkeypatch.setattr(publisher, "publish_once", fail_once)
    with caplog.at_level("ERROR"):
        await publisher._run()

    assert calls == 1
    assert "outbox_publish_iteration_failed" in caplog.text
    assert "deterministic discovery failure" in caplog.text
