from __future__ import annotations

import json
import sys
from types import SimpleNamespace
from typing import ClassVar

import pytest

from orbitchat.maintenance import cleanup
from orbitchat.maintenance.service import RetentionCleanupResult, RetentionService


class FakeSessionContext:
    async def __aenter__(self) -> object:
        return object()

    async def __aexit__(self, exc_type: object, exc: object, traceback: object) -> None:
        del exc_type, exc, traceback


class FakeDatabase:
    instances: ClassVar[list[FakeDatabase]] = []

    def __init__(self, settings: object) -> None:
        self.settings = settings
        self.closed = False
        self.instances.append(self)

    def sessions(self) -> FakeSessionContext:
        return FakeSessionContext()

    async def close(self) -> None:
        self.closed = True


class FakeRetentionService:
    def __init__(self, session: object, settings: object) -> None:
        self.session = session
        self.settings = settings

    async def cleanup(self, *, limit: int) -> RetentionCleanupResult:
        assert limit == 23
        return RetentionCleanupResult(5, 6, 7, 8)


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
        "media_evictions": 0,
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


async def test_run_uses_configured_database_and_always_closes_it(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    settings = SimpleNamespace(environment="test")
    FakeDatabase.instances.clear()
    monkeypatch.setattr(cleanup, "get_settings", lambda: settings)
    monkeypatch.setattr(cleanup, "Database", FakeDatabase)
    monkeypatch.setattr(cleanup, "RetentionService", FakeRetentionService)

    result = await cleanup._run(23)  # pyright: ignore[reportPrivateUsage]

    assert result == RetentionCleanupResult(5, 6, 7, 8)
    assert len(FakeDatabase.instances) == 1
    assert FakeDatabase.instances[0].settings is settings
    assert FakeDatabase.instances[0].closed is True
