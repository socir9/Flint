from __future__ import annotations

from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import delete

from orbitchat.config import Settings
from orbitchat.core.pagination import encode_cursor
from orbitchat.db.models import UserProfile
from orbitchat.db.session import Database
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


def test_profile_read_and_update(api_client: TestClient) -> None:
    access_token, _, _ = register(api_client)
    updated = api_client.patch(
        "/api/v1/users/me",
        headers=authorization(access_token),
        json={
            "display_name": "  Alice Updated  ",
            "bio": "  Computing pioneer  ",
            "accent_color": "#A1B2C3",
            "presence_preference": "friends",
            "status_text": "  Analytical Engine  ",
        },
    )
    assert updated.status_code == 200
    assert updated.json()["display_name"] == "Alice Updated"
    assert updated.json()["bio"] == "Computing pioneer"
    assert updated.json()["presence_preference"] == "friends"
    assert updated.json()["status_text"] == "Analytical Engine"

    empty_display = api_client.patch(
        "/api/v1/users/me",
        headers=authorization(access_token),
        json={"display_name": "   "},
    )
    assert empty_display.status_code == 422
    unchanged_preference = api_client.patch(
        "/api/v1/users/me",
        headers=authorization(access_token),
        json={"presence_preference": None},
    )
    assert unchanged_preference.status_code == 200
    assert unchanged_preference.json()["presence_preference"] == "friends"


def test_get_user_and_cursor_search(api_client: TestClient) -> None:
    alice_access, _, _ = register(api_client, "alice")
    for username in ("bob.one", "bob.two", "bob.three"):
        register(api_client, username)

    first = api_client.get(
        "/api/v1/users/search",
        headers=authorization(alice_access),
        params={"q": "bob", "limit": 2},
    )
    assert first.status_code == 200
    assert [item["username"] for item in first.json()["items"]] == ["bob.one", "bob.three"]
    cursor = first.json()["next_cursor"]
    assert cursor

    second = api_client.get(
        "/api/v1/users/search",
        headers=authorization(alice_access),
        params={"q": "bob", "limit": 2, "cursor": cursor},
    )
    assert second.status_code == 200
    assert [item["username"] for item in second.json()["items"]] == ["bob.two"]
    assert second.json()["next_cursor"] is None

    target_id = first.json()["items"][0]["id"]
    public = api_client.get(f"/api/v1/users/{target_id}", headers=authorization(alice_access))
    assert public.status_code == 200
    assert "bio" not in public.json()

    bad_cursor = api_client.get(
        "/api/v1/users/search",
        headers=authorization(alice_access),
        params={"q": "bob", "cursor": f"{cursor}tampered"},
    )
    assert bad_cursor.status_code == 400
    assert bad_cursor.json()["error"]["code"] == "invalid_cursor"


def test_search_treats_username_prefix_as_literal_text(api_client: TestClient) -> None:
    token, _, _ = register(api_client, "searcher")
    for username in ("orbit_one", "orbit_two", "orbitxthree", "unrelated"):
        register(api_client, username)
    headers = authorization(token)
    first = api_client.get(
        "/api/v1/users/search", headers=headers, params={"q": "ORBIT_", "limit": 1}
    )
    assert first.status_code == 200
    assert [item["username"] for item in first.json()["items"]] == ["orbit_one"]
    second = api_client.get(
        "/api/v1/users/search",
        headers=headers,
        params={"q": "orbit_", "limit": 1, "cursor": first.json()["next_cursor"]},
    )
    assert second.status_code == 200
    assert [item["username"] for item in second.json()["items"]] == ["orbit_two"]
    assert second.json()["next_cursor"] is None
    wildcard = api_client.get("/api/v1/users/search", headers=headers, params={"q": "or%"})
    assert wildcard.status_code == 200
    assert wildcard.json()["items"] == []


def test_search_rejects_short_query_and_malformed_signed_cursor(
    api_client: TestClient, integration_settings: Settings
) -> None:
    access_token, _, _ = register(api_client, "alice")
    headers = authorization(access_token)
    short = api_client.get("/api/v1/users/search", headers=headers, params={"q": "  "})
    assert short.status_code == 422
    assert short.json()["error"]["code"] == "search_query_too_short"

    malformed = encode_cursor({"username": "bob", "id": "not-a-uuid"}, integration_settings)
    invalid = api_client.get(
        "/api/v1/users/search",
        headers=headers,
        params={"q": "bob", "cursor": malformed},
    )
    assert invalid.status_code == 400
    assert invalid.json()["error"]["code"] == "invalid_cursor"


def test_missing_user_and_unauthenticated_profile(api_client: TestClient) -> None:
    access_token, _, _ = register(api_client)
    missing = api_client.get(
        "/api/v1/users/00000000-0000-0000-0000-000000000001",
        headers=authorization(access_token),
    )
    assert missing.status_code == 404
    assert api_client.get("/api/v1/users/me").status_code == 401


async def test_missing_profile_fails_read_and_update_closed(
    api_client: TestClient, integration_settings: Settings
) -> None:
    access_token, _, _ = register(api_client, "profileless")
    headers = authorization(access_token)
    user_id = api_client.get("/api/v1/users/me", headers=headers).json()["id"]
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(delete(UserProfile).where(UserProfile.user_id == UUID(user_id)))
            await session.commit()

        missing_read = api_client.get("/api/v1/users/me", headers=headers)
        missing_update = api_client.patch(
            "/api/v1/users/me", headers=headers, json={"bio": "must not persist"}
        )
        assert (missing_read.status_code, missing_read.json()["error"]["code"]) == (
            500,
            "profile_missing",
        )
        assert (missing_update.status_code, missing_update.json()["error"]["code"]) == (
            500,
            "profile_missing",
        )
        async with database.sessions() as session:
            assert await session.get(UserProfile, UUID(user_id)) is None
    finally:
        await database.close()
