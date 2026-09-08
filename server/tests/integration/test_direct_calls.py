from datetime import UTC, datetime, timedelta
from uuid import UUID, uuid4

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import func, select

from orbitchat.config import Settings
from orbitchat.db.models import DirectCall, OutboxEvent
from orbitchat.db.session import Database
from tests.helpers import authorization
from tests.integration.test_media_api import _account, _direct_conversation

pytestmark = pytest.mark.integration


def test_direct_call_lifecycle_and_authorization(api_client: TestClient) -> None:
    alice, _ = _account(api_client, "call_alice")
    bob, _ = _account(api_client, "call_bob")
    outsider, _ = _account(api_client, "call_outsider")
    conversation = _direct_conversation(api_client, alice, bob)
    path = f"/api/v1/media/direct-calls/{conversation}"
    call_id = str(uuid4())

    def action(token: str, name: str, identity: str = call_id):
        return api_client.post(
            path, headers=authorization(token), json={"call_id": identity, "action": name}
        )

    assert action(outsider, "start").status_code == 404
    started = action(alice, "start")
    assert started.status_code == 200, started.text
    assert started.json()["state"] == "ringing"
    assert action(alice, "start").json() == started.json()
    assert action(bob, "start", str(uuid4())).status_code == 409
    assert action(alice, "accept").status_code == 403
    assert action(outsider, "accept").status_code == 404
    assert (
        api_client.get("/api/v1/media/direct-calls", headers=authorization(outsider)).json()[
            "items"
        ]
        == []
    )
    assert (
        api_client.get("/api/v1/media/direct-calls", headers=authorization(bob)).json()["items"][0][
            "call_id"
        ]
        == call_id
    )
    assert action(bob, "accept").json()["state"] == "accepted"
    assert action(bob, "accept").status_code == 200
    assert action(alice, "end").json()["state"] == "ended"
    assert action(bob, "accept").status_code == 409
    next_id = str(uuid4())
    assert action(alice, "start", next_id).status_code == 200
    assert action(bob, "decline", next_id).json()["state"] == "declined"
    assert action(alice, "end", call_id).status_code == 409
    cancelled = str(uuid4())
    assert action(alice, "start", cancelled).status_code == 200
    assert action(alice, "end", cancelled).status_code == 200
    assert action(bob, "accept", cancelled).status_code == 409


async def test_expired_and_blocked_calls_cannot_be_accepted_and_starts_are_idempotent(
    api_client: TestClient, integration_settings: Settings
) -> None:
    alice, _ = _account(api_client, "expiry_alice")
    bob, bob_id = _account(api_client, "expiry_bob")
    conversation = _direct_conversation(api_client, alice, bob)
    path = f"/api/v1/media/direct-calls/{conversation}"
    call_id = str(uuid4())
    command = {"action": "start", "call_id": call_id}
    assert api_client.post(path, headers=authorization(alice), json=command).status_code == 200
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            count = await session.scalar(select(func.count()).select_from(OutboxEvent))
        assert api_client.post(path, headers=authorization(alice), json=command).status_code == 200
        async with database.sessions() as session:
            assert await session.scalar(select(func.count()).select_from(OutboxEvent)) == count
            call = await session.get(DirectCall, UUID(conversation))
            assert call is not None
            call.expires_at = datetime.now(UTC) - timedelta(seconds=1)
            await session.commit()
        response = api_client.get("/api/v1/media/direct-calls", headers=authorization(bob))
        assert response.json()["items"][0]["state"] == "expired"
        assert (
            api_client.post(
                path, headers=authorization(bob), json={"action": "accept", "call_id": call_id}
            ).status_code
            == 409
        )
        command["call_id"] = str(uuid4())
        assert api_client.post(path, headers=authorization(alice), json=command).status_code == 200
        assert (
            api_client.post(f"/api/v1/blocks/{bob_id}", headers=authorization(alice)).status_code
            == 204
        )
        assert (
            api_client.get("/api/v1/media/direct-calls", headers=authorization(bob)).json()["items"]
            == []
        )
        assert (
            api_client.post(
                path,
                headers=authorization(bob),
                json={"action": "accept", "call_id": command["call_id"]},
            ).status_code
            == 403
        )
    finally:
        await database.close()
