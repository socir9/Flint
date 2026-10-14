import asyncio
from pathlib import Path
from types import SimpleNamespace

import pytest

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.uploads.spool import reserve_spool, spool_response
from tests.unit.test_upload_streaming import GeneratedResponse


def test_spool_budget_limits_concurrency_and_bytes_and_releases_after_error(tmp_path: Path) -> None:
    settings = Settings(
        upload_spool_directory=tmp_path,
        upload_spool_max_concurrent=1,
        upload_spool_max_bytes=100,
        upload_spool_min_free_bytes=0,
    )
    with pytest.raises(RuntimeError), reserve_spool(50, settings):
        with pytest.raises(ApiError) as blocked, reserve_spool(1, settings):
            pass
        assert blocked.value.status_code == 503
        raise RuntimeError("completion cancelled")
    with reserve_spool(100, settings):
        pass
    with pytest.raises(ApiError), reserve_spool(101, settings):
        pass
    with reserve_spool(0, settings):
        pass


async def test_spool_free_space_checks_fail_closed_and_close_response(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(
        "orbitchat.uploads.spool.shutil.disk_usage", lambda _: SimpleNamespace(free=5)
    )
    settings = Settings(upload_spool_directory=tmp_path, upload_spool_min_free_bytes=4)
    with pytest.raises(ApiError), reserve_spool(2, settings):
        pass
    response = GeneratedResponse(10)
    with pytest.raises(OSError, match="free-space reserve"):
        await spool_response(response, 10, directory=tmp_path, min_free_bytes=6)
    assert response.closed and response.released
    assert await asyncio.to_thread(lambda: list(tmp_path.iterdir())) == []
