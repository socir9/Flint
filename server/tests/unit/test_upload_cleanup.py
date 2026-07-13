from __future__ import annotations

import sys

import pytest

from orbitchat.uploads import cleanup


def test_cleanup_cli_reports_deleted_count(
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    async def fake_run(limit: int) -> int:
        assert limit == 7
        return 3

    monkeypatch.setattr(cleanup, "_run", fake_run)
    monkeypatch.setattr(sys, "argv", ["upload-cleanup", "--limit", "7"])
    cleanup.main()
    assert capsys.readouterr().out == "deleted_uploads=3\n"


def test_cleanup_cli_rejects_unsafe_batch_limit(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(sys, "argv", ["upload-cleanup", "--limit", "10001"])
    with pytest.raises(SystemExit) as raised:
        cleanup.main()
    assert raised.value.code == 2
