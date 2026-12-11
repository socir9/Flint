from unittest.mock import Mock

import pytest

from orbitchat.config import Settings
from orbitchat.uploads.worker import MultipartWorker


@pytest.mark.asyncio
@pytest.mark.parametrize("concurrency", [4, 8])
async def test_idle_multipart_polls_start_at_distinct_offsets(
    monkeypatch: pytest.MonkeyPatch,
    concurrency: int,
) -> None:
    worker = MultipartWorker(
        Mock(), Mock(), Settings(multipart_verification_concurrency=concurrency)
    )
    verify_offsets = []
    cleanup_offsets = []

    async def verify(*, start_delay: float = 0.0) -> None:
        verify_offsets.append(start_delay)

    async def cleanup(*, start_delay: float = 0.0) -> None:
        cleanup_offsets.append(start_delay)

    monkeypatch.setattr(worker, "_verification_loop", verify)
    monkeypatch.setattr(worker, "_cleanup_loop", cleanup)
    await worker._run()
    spacing = 2.0 / concurrency
    assert sorted(verify_offsets) == [index * spacing for index in range(concurrency)]
    assert cleanup_offsets == [spacing / 2]
