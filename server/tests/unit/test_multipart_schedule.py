from unittest.mock import Mock

import pytest

from orbitchat.config import Settings
from orbitchat.uploads.worker import MultipartWorker


@pytest.mark.asyncio
async def test_idle_multipart_polls_start_at_distinct_offsets(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    worker = MultipartWorker(Mock(), Mock(), Settings(multipart_verification_concurrency=4))
    verify_offsets = []
    cleanup_offsets = []

    async def verify(*, start_delay: float = 0.0) -> None:
        verify_offsets.append(start_delay)

    async def cleanup(*, start_delay: float = 0.0) -> None:
        cleanup_offsets.append(start_delay)

    monkeypatch.setattr(worker, "_verification_loop", verify)
    monkeypatch.setattr(worker, "_cleanup_loop", cleanup)
    await worker._run()
    assert sorted(verify_offsets) == [0.0, 0.5, 1.0, 1.5]
    assert cleanup_offsets == [0.25]
