from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime
from uuid import UUID

import pytest
from fastapi.testclient import TestClient

from orbitchat.config import Settings
from orbitchat.db.models import FriendRequest, FriendRequestState, Friendship, UserBlock
from orbitchat.db.session import Database
from orbitchat.relationships.service import canonical_friendship
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


def test_friend_request_lifecycle_and_direct_conversation_authorization(
    api_client: TestClient,
) -> None:
    alice_token, _, _ = register(api_client, "alice")
    bob_token, _, bob = register(api_client, "bob")
    outsider_token, _, _ = register(api_client, "outsider")
    alice_headers = authorization(alice_token)
    bob_headers = authorization(bob_token)

    created = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob["session"]["id"]},
    )
    # Session IDs are never accepted as user IDs.
    assert created.status_code == 404

    bob_me = api_client.get("/api/v1/users/me", headers=bob_headers).json()
    alice_me = api_client.get("/api/v1/users/me", headers=alice_headers).json()
    created = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_me["id"]},
    )
    assert created.status_code == 201, created.text
    request_id = created.json()["id"]
    assert created.json()["direction"] == "outgoing"

    incoming = api_client.get("/api/v1/friends/requests", headers=bob_headers)
    assert incoming.status_code == 200
    assert incoming.json()["items"][0]["direction"] == "incoming"
    assert (
        api_client.post(
            f"/api/v1/friends/requests/{request_id}/accept", headers=alice_headers
        ).status_code
        == 404
    )

    accepted = api_client.post(f"/api/v1/friends/requests/{request_id}/accept", headers=bob_headers)
    assert accepted.status_code == 200
    assert accepted.json()["state"] == "accepted"
    assert (
        api_client.post(
            f"/api/v1/friends/requests/{request_id}/accept", headers=bob_headers
        ).status_code
        == 409
    )
    already_friends = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_me["id"]},
    )
    assert already_friends.status_code == 409
    assert already_friends.json()["error"]["code"] == "already_friends"

    alice_friends = api_client.get("/api/v1/friends", headers=alice_headers).json()["items"]
    bob_friends = api_client.get("/api/v1/friends", headers=bob_headers).json()["items"]
    assert [item["user"]["id"] for item in alice_friends] == [bob_me["id"]]
    assert [item["user"]["id"] for item in bob_friends] == [alice_me["id"]]

    conversation = api_client.post(
        "/api/v1/direct-conversations",
        headers=alice_headers,
        json={"participant_id": bob_me["id"]},
    )
    assert conversation.status_code == 201, conversation.text
    conversation_id = conversation.json()["id"]
    assert {item["id"] for item in conversation.json()["participants"]} == {
        alice_me["id"],
        bob_me["id"],
    }
    duplicate = api_client.post(
        "/api/v1/direct-conversations",
        headers=bob_headers,
        json={"participant_id": alice_me["id"]},
    )
    assert duplicate.status_code == 201
    assert duplicate.json()["id"] == conversation_id
    fetched = api_client.get(
        f"/api/v1/direct-conversations/{conversation_id}", headers=alice_headers
    )
    assert fetched.status_code == 200
    assert fetched.json()["id"] == conversation_id
    assert (
        len(api_client.get("/api/v1/direct-conversations", headers=bob_headers).json()["items"])
        == 1
    )
    assert (
        api_client.get(
            f"/api/v1/direct-conversations/{conversation_id}", headers=authorization(outsider_token)
        ).status_code
        == 404
    )

    removed = api_client.delete(f"/api/v1/friends/{bob_me['id']}", headers=alice_headers)
    assert removed.status_code == 204
    removed_again = api_client.delete(f"/api/v1/friends/{bob_me['id']}", headers=alice_headers)
    assert removed_again.status_code == 404
    assert removed_again.json()["error"]["code"] == "friendship_not_found"
    denied = api_client.post(
        "/api/v1/direct-conversations",
        headers=alice_headers,
        json={"participant_id": bob_me["id"]},
    )
    assert denied.status_code == 403


def test_rejection_block_cleanup_and_privacy(api_client: TestClient) -> None:
    alice_token, _, _ = register(api_client, "alice")
    bob_token, _, _ = register(api_client, "bob")
    alice_headers = authorization(alice_token)
    bob_headers = authorization(bob_token)
    alice_id = api_client.get("/api/v1/users/me", headers=alice_headers).json()["id"]
    bob_id = api_client.get("/api/v1/users/me", headers=bob_headers).json()["id"]

    request = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_id},
    ).json()
    rejected = api_client.post(
        f"/api/v1/friends/requests/{request['id']}/reject", headers=bob_headers
    )
    assert rejected.status_code == 200
    assert rejected.json()["state"] == "rejected"

    second = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_id},
    )
    assert second.status_code == 201
    assert api_client.post(f"/api/v1/blocks/{alice_id}", headers=bob_headers).status_code == 204
    assert api_client.get("/api/v1/friends/requests", headers=alice_headers).json()["items"] == []
    blocks = api_client.get("/api/v1/blocks", headers=bob_headers).json()["items"]
    assert blocks[0]["user"]["id"] == alice_id
    assert api_client.get(f"/api/v1/users/{bob_id}", headers=alice_headers).status_code == 404
    blocked_request = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_id},
    )
    assert blocked_request.status_code == 409
    assert blocked_request.json()["error"]["code"] == "relationship_blocked"
    blocked_conversation = api_client.post(
        "/api/v1/direct-conversations",
        headers=alice_headers,
        json={"participant_id": bob_id},
    )
    assert blocked_conversation.status_code == 409
    assert blocked_conversation.json()["error"]["code"] == "relationship_blocked"
    assert api_client.post(f"/api/v1/blocks/{bob_id}", headers=alice_headers).status_code == 204
    assert api_client.delete(f"/api/v1/blocks/{bob_id}", headers=alice_headers).status_code == 204
    assert api_client.delete(f"/api/v1/blocks/{bob_id}", headers=alice_headers).status_code == 404
    assert api_client.post(f"/api/v1/blocks/{alice_id}", headers=alice_headers).status_code == 422


def test_opposing_concurrent_friend_requests_have_one_winner(api_client: TestClient) -> None:
    alice_token, _, _ = register(api_client, "alice")
    bob_token, _, _ = register(api_client, "bob")
    alice_headers = authorization(alice_token)
    bob_headers = authorization(bob_token)
    alice_id = api_client.get("/api/v1/users/me", headers=alice_headers).json()["id"]
    bob_id = api_client.get("/api/v1/users/me", headers=bob_headers).json()["id"]

    def send(headers: dict[str, str], recipient_id: str) -> int:
        return api_client.post(
            "/api/v1/friends/requests",
            headers=headers,
            json={"recipient_id": recipient_id},
        ).status_code

    with ThreadPoolExecutor(max_workers=2) as executor:
        results = list(
            executor.map(
                lambda args: send(*args),
                [(alice_headers, bob_id), (bob_headers, alice_id)],
            )
        )
    assert sorted(results) == [201, 409]


def test_relationship_routes_require_authentication(api_client: TestClient) -> None:
    assert api_client.get("/api/v1/friends").status_code == 401
    assert api_client.get("/api/v1/blocks").status_code == 401
    assert api_client.get("/api/v1/direct-conversations").status_code == 401


async def test_friend_acceptance_rechecks_block_state_before_commit(
    api_client: TestClient, integration_settings: Settings
) -> None:
    alice_token, _, _ = register(api_client, "alice")
    bob_token, _, _ = register(api_client, "bob")
    alice_headers = authorization(alice_token)
    bob_headers = authorization(bob_token)
    alice_id = api_client.get("/api/v1/users/me", headers=alice_headers).json()["id"]
    bob_id = api_client.get("/api/v1/users/me", headers=bob_headers).json()["id"]
    request = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_id},
    ).json()

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            session.add(
                UserBlock(
                    blocker_id=UUID(bob_id),
                    blocked_id=UUID(alice_id),
                    created_at=datetime.now(UTC),
                )
            )
            await session.commit()

        blocked = api_client.post(
            f"/api/v1/friends/requests/{request['id']}/accept", headers=bob_headers
        )
        assert blocked.status_code == 409
        assert blocked.json()["error"]["code"] == "relationship_blocked"

        async with database.sessions() as session:
            stored_request = await session.get(FriendRequest, UUID(request["id"]))
            low, high = canonical_friendship(UUID(alice_id), UUID(bob_id))
            friendship = await session.get(Friendship, (low, high))
            assert stored_request is not None
            assert stored_request.state is FriendRequestState.PENDING
            assert stored_request.responded_at is None
            assert friendship is None
    finally:
        await database.close()
