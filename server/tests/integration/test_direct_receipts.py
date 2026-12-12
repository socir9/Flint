from datetime import datetime

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import OutboxEvent
from orbitchat.db.session import Database
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


def _account(client: TestClient, name: str) -> tuple[str, str]:
    token, _, _ = register(client, name)
    me = client.get("/api/v1/users/me", headers=authorization(token)).json()
    return token, str(me["id"])


async def test_receipt252(api_client: TestClient, integration_settings: Settings) -> None:
    alice_token, alice_id = _account(api_client, "alice")
    bob_token, bob_id = _account(api_client, "bob")
    outsider_token, _ = _account(api_client, "outsider")
    alice_headers = authorization(alice_token)
    bob_headers = authorization(bob_token)
    friend_request = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_id},
    ).json()
    assert (
        api_client.post(
            f"/api/v1/friends/requests/{friend_request['id']}/accept", headers=bob_headers
        ).status_code
        == 200
    )
    conversation = api_client.post(
        "/api/v1/direct-conversations",
        headers=alice_headers,
        json={"participant_id": bob_id},
    ).json()
    conversation_id = conversation["id"]
    first = api_client.post(
        f"/api/v1/direct-conversations/{conversation_id}/messages",
        headers={**alice_headers, "Idempotency-Key": "dm-one"},
        json={"content": "Private hello", "client_nonce": "alice-1"},
    )
    assert first.status_code == 201, first.text

    root = f"/api/v1/direct-conversations/{conversation_id}"
    url = root + "/delivery"
    data = {"message_id": first.json()["id"]}
    assert api_client.put(url, headers=alice_headers, json=data).status_code == 422
    assert api_client.put(url, headers=authorization(outsider_token), json=data).status_code == 404
    assert api_client.get(root + "/receipts", headers=alice_headers).json()["delivered"] is None
    second = api_client.post(
        root + "/messages",
        headers={**alice_headers, "Idempotency-Key": "dm-two"},
        json={"content": "next", "client_nonce": "alice-2"},
    ).json()["id"]
    for mid in (second, second, data["message_id"]):
        assert api_client.put(url, headers=bob_headers, json={"message_id": mid}).status_code == 204
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            events = list(
                await session.scalars(
                    select(OutboxEvent).where(OutboxEvent.event_type == "conversation.updated")
                )
            )
            receipts = [event for event in events if "last_delivered_message_id" in event.data]
            assert len(receipts) == 2
            assert {str(event.recipient_user_id) for event in receipts} == {alice_id, bob_id}
            assert all(event.data["last_delivered_message_id"] == second for event in receipts)
    finally:
        await database.close()
    with TestClient(create_app(integration_settings)) as restarted:
        result = restarted.get(root + "/receipts", headers=alice_headers).json()
    assert result["delivered"]["message_id"] == second and result["read"] is None
    response = api_client.put(
        root + "/read-state", headers=bob_headers, json={"last_read_message_id": data["message_id"]}
    )
    assert response.is_success
    with TestClient(create_app(integration_settings)) as restarted:
        read = restarted.get(root + "/receipts", headers=alice_headers).json()["read"]
    assert read["message_id"] == data["message_id"]
    assert read["read_at"] == response.json()["last_read_at"]
    assert read["created_at"] == first.json()["created_at"]
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            event = await session.scalar(
                select(OutboxEvent).where(OutboxEvent.event_type == "read_state.updated")
            )
            assert event is not None
            assert datetime.fromisoformat(event.data["created_at"]) == datetime.fromisoformat(
                first.json()["created_at"]
            )
    finally:
        await database.close()
