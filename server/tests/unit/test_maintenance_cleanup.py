from __future__ import annotations

import json
import sys

import pytest

from orbitchat.maintenance import cleanup
from orbitchat.maintenance.service import RetentionCleanupResult, RetentionService


def test_maintenance_cli_reports_bounded_cleanup(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    async def fake_run(limit: int) -> RetentionCleanupResult:
        assert limit == 7
        return RetentionCleanupResult(1, 2, 3, 4)

    monkeypatch.setattr(cleanup, "_run", fake_run)
    monkeypatch.setattr(sys, "argv", ["retention-cleanup", "--limit", "7"])
    cleanup.main()
    assert json.loads(capsys.readouterr().out) == {
        "media_grants": 2,
        "media_participants": 3,
        "media_webhook_events": 4,
        "outbox_events": 1,
    }


def test_maintenance_cleanup_rejects_unsafe_limits(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(sys, "argv", ["retention-cleanup", "--limit", "10001"])
    with pytest.raises(SystemExit):
        cleanup.main()


async def test_retention_service_rejects_unsafe_limit_without_database_access() -> None:
    service = RetentionService(None, None)  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="between 1 and 10000"):
        await service.cleanup(limit=0)
