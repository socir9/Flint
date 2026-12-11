from __future__ import annotations

import asyncio

import pytest
from fastapi.testclient import TestClient
from pydantic import SecretStr
from sqlalchemy import text

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.session import Database
from tests.integration.test_messages_api import _account, _community_with_member, _message

pytestmark = pytest.mark.integration
METRICS_TOKEN = "private-observation-fixture-metrics-token"


@pytest.mark.parametrize("mode", ["observe", "enforce"])
async def test_budget_contention_reports_observation_coverage_or_retry_details(
    integration_settings: Settings, mode: str
) -> None:
    settings = integration_settings.model_copy(
        update={
            "message_budget_mode": mode,
            "message_budget_attempts": 1,
            "metrics_enabled": True,
            "metrics_token": SecretStr(METRICS_TOKEN),
        }
    )
    with TestClient(create_app(settings)) as client:
        owner, owner_id = _account(client, "observe.concurrent")
        peer, _ = _account(client, "observe.concurrent.peer")
        _, channel, _ = _community_with_member(client, owner, peer)
        database = Database(settings)
        try:
            async with database.sessions() as session, session.begin():
                await session.execute(
                    text("SELECT pg_advisory_xact_lock(hashtextextended(:key, 0))"),
                    {"key": f"message-budget:{owner_id}"},
                )
                busy = await asyncio.wait_for(
                    asyncio.to_thread(
                        _message, client, channel, owner, "contended", "calibration-a"
                    ),
                    timeout=5,
                )
            if mode == "enforce":
                assert busy.status_code == 503
                assert busy.headers["Retry-After"] == "1"
                assert busy.json()["error"]["details"]["retry_after_seconds"] == 1
                return

            assert busy.status_code == 201
            for key in ("calibration-b", "calibration-c"):
                result = await asyncio.to_thread(_message, client, channel, owner, "fixture", key)
                assert result.status_code == 201
            replay = await asyncio.to_thread(
                _message, client, channel, owner, "fixture", "calibration-c"
            )
            assert replay.status_code == 200
            report = client.get(
                "/api/v1/metrics", headers={"X-OrbitChat-Metrics-Token": METRICS_TOKEN}
            )
            assert report.status_code == 200
            observations = dict(
                line.split()
                for line in report.text.splitlines()
                if line.startswith("orbitchat_message_budget_observe_")
            )
            assert {name: float(value) for name, value in observations.items()} == {
                "orbitchat_message_budget_observe_committed_total": 3,
                "orbitchat_message_budget_observe_unmetered_commits_total": 1,
                "orbitchat_message_budget_observe_exceeded_commits_total": 1,
            }
        finally:
            await database.close()
