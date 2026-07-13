from __future__ import annotations

import pytest
from fastapi.testclient import TestClient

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


def test_missing_user_and_unauthenticated_profile(api_client: TestClient) -> None:
    access_token, _, _ = register(api_client)
    missing = api_client.get(
        "/api/v1/users/00000000-0000-0000-0000-000000000001",
        headers=authorization(access_token),
    )
    assert missing.status_code == 404
    assert api_client.get("/api/v1/users/me").status_code == 401
