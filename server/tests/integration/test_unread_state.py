from uuid import uuid4

import pytest
from fastapi.testclient import TestClient

from tests.helpers import authorization
from tests.integration.test_media_api import _account, _direct_conversation, _voice_community

pytestmark = pytest.mark.integration


def test_unread_recovery_and_authorization(api_client: TestClient) -> None:
    alice, _ = _account(api_client, "unread_alice")
    bob, _ = _account(api_client, "unread_bob")
    outsider, _ = _account(api_client, "unread_outsider")
    conversation = _direct_conversation(api_client, alice, bob)
    server, _, _ = _voice_community(api_client, alice, bob)
    channel = api_client.post(
        f"/api/v1/servers/{server['id']}/channels",
        headers=authorization(alice),
        json={"type": "text", "name": "unread"},
    ).json()["id"]
    for scope in (f"direct-conversations/{conversation}", f"channels/{channel}"):
        base = f"/api/v1/{scope}"
        assert (
            api_client.get(base + "/read-state", headers=authorization(outsider)).status_code == 404
        )
        assert (
            api_client.get(base + "/read-state", headers=authorization(bob)).json()["unread_count"]
            == 0
        )
        message = api_client.post(
            base + "/messages",
            headers={**authorization(alice), "Idempotency-Key": str(uuid4())},
            json={"content": "Unread"},
        )
        assert message.status_code == 201, message.text
        assert (
            api_client.get(base + "/read-state", headers=authorization(bob)).json()["unread_count"]
            == 1
        )
        assert (
            api_client.get(base + "/read-state", headers=authorization(alice)).json()[
                "unread_count"
            ]
            == 0
        )
        assert (
            api_client.put(
                base + "/read-state",
                headers=authorization(bob),
                json={"last_read_message_id": message.json()["id"]},
            ).status_code
            == 200
        )
        assert (
            api_client.get(base + "/read-state", headers=authorization(bob)).json()["unread_count"]
            == 0
        )
