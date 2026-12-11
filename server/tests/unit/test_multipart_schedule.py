import asyncio
from unittest.mock import Mock

import pytest

from orbitchat.config import Settings
from orbitchat.uploads.worker import MultipartWorker


@pytest.mark.asyncio
@pytest.mark.parametrize("concurrency", [4, 8])
async def test_idle_multipart_polls_get_distinct_offsets(
    monkeypatch: pytest.MonkeyPatch,
    concurrency: int,
) -> None:
    worker = MultipartWorker(
        Mock(), Mock(), Settings(multipart_verification_concurrency=concurrency)
    )
    verify_offsets = []
    cleanup_offsets = []

    async def verify(*, idle_offset: float = 0.0) -> None:
        verify_offsets.append(idle_offset)

    async def cleanup(*, idle_offset: float = 0.0) -> None:
        cleanup_offsets.append(idle_offset)

    monkeypatch.setattr(worker, "_verification_loop", verify)
    monkeypatch.setattr(worker, "_cleanup_loop", cleanup)
    await worker._run()
    spacing = 2.0 / concurrency
    assert sorted(verify_offsets) == [index * spacing for index in range(concurrency)]
    assert cleanup_offsets == [spacing / 2]


async def test_phase_shift_starts_only_after_the_first_empty_claim(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    worker = MultipartWorker(Mock(), Mock(), Settings())
    outcome = iter((True, False, False))
    trace = []

    class EndLoop(Exception):
        pass

    async def verify() -> bool:
        result = next(outcome)
        trace.append(("verify", result))
        return result

    async def sleep(delay: float) -> None:
        trace.append(("sleep", delay))
        if len(trace) == 6:
            raise EndLoop

    monkeypatch.setattr(worker, "run_once", verify)
    monkeypatch.setattr(asyncio, "sleep", sleep)
    with pytest.raises(EndLoop):
        await worker._verification_loop(idle_offset=0.5)
    assert trace == [
        ("verify", True),
        ("sleep", 0.25),
        ("verify", False),
        ("sleep", 2.5),
        ("verify", False),
        ("sleep", 2.0),
    ]
