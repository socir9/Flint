from __future__ import annotations

import pytest
from fastapi.testclient import TestClient

from tests.helpers import authorization, register
from tests.integration.test_uploads_api import PNG_1X1, _prepare, _upload

pytestmark = pytest.mark.integration


def test_public_appearance_and_private_presence_are_separate(api_client: TestClient) -> None:
    alice, _, _ = register(api_client, "profile.alice")
    bob, _, _ = register(api_client, "profile.bob")
    own = authorization(alice)
    updated = api_client.patch(
        "/api/v1/users/me",
        headers=own,
        json={
            "bio": "Public biography",
            "accent_color": "#123456",
            "pill_style": 1,
            "pill_secondary_color": "#ABCDEF",
            "status_text": "Hello",
            "presence_preference": "friends",
        },
    )
    assert updated.status_code == 200, updated.text
    user_id = updated.json()["id"]
    url = f"/api/v1/users/{user_id}/profile"
    peer = api_client.get(url, headers=authorization(bob))
    assert peer.status_code == 200
    assert peer.json()["pill_style"] == 1
    assert peer.json()["accent_color"] == "#123456"
    assert peer.json()["pill_secondary_color"] == "#ABCDEF"
    assert peer.json()["bio"] == "Public biography"
    assert "presence_preference" not in peer.json()
    assert (
        "bio" not in api_client.get(f"/api/v1/users/{user_id}", headers=authorization(bob)).json()
    )
    assert api_client.get(url).status_code == 401
    assert (
        api_client.post(f"/api/v1/blocks/{user_id}", headers=authorization(bob)).status_code == 204
    )
    assert api_client.get(url, headers=authorization(bob)).status_code == 404


def test_banner_ownership_readiness_download_and_delete_boundary(api_client: TestClient) -> None:
    alice, _, _ = register(api_client, "banner.alice")
    bob, _, _ = register(api_client, "banner.bob")
    own, peer = authorization(alice), authorization(bob)
    upload = _prepare(
        api_client,
        alice,
        None,
        PNG_1X1,
        filename="banner.png",
        content_type="image/png",
        purpose="avatar",
    ).json()
    patch = {"banner_upload_id": upload["id"], "pill_style": 2}
    assert api_client.patch("/api/v1/users/me", headers=own, json=patch).status_code == 422
    _upload(upload, PNG_1X1, "banner.png", "image/png")
    assert (
        api_client.post(
            f"/api/v1/uploads/{upload['id']}/complete", headers=own, json={}
        ).status_code
        == 200
    )
    assert api_client.patch("/api/v1/users/me", headers=peer, json=patch).status_code == 422
    updated = api_client.patch("/api/v1/users/me", headers=own, json=patch)
    assert updated.status_code == 200, updated.text
    user_id = updated.json()["id"]
    content = f"/api/v1/uploads/{upload['id']}/content"
    assert api_client.get(content, headers=peer).content == PNG_1X1
    assert api_client.get(content).status_code == 401
    assert api_client.delete(f"/api/v1/uploads/{upload['id']}", headers=own).status_code == 409
    assert (
        api_client.patch("/api/v1/users/me", headers=own, json={"pill_style": 0}).status_code == 200
    )
    assert api_client.get(content, headers=peer).status_code == 404
    assert (
        api_client.get(f"/api/v1/users/{user_id}/profile", headers=peer).json()["banner_storage_id"]
        is None
    )
    assert (
        api_client.patch("/api/v1/users/me", headers=own, json={"pill_style": 2}).status_code == 200
    )
    assert api_client.post(f"/api/v1/blocks/{user_id}", headers=peer).status_code == 204
    assert api_client.get(content, headers=peer).status_code == 404
    assert (
        api_client.patch(
            "/api/v1/users/me", headers=own, json={"banner_upload_id": None}
        ).status_code
        == 200
    )
    assert api_client.delete(f"/api/v1/uploads/{upload['id']}", headers=own).status_code == 204


@pytest.mark.parametrize(
    "patch", [{"pill_style": -1}, {"pill_style": 3}, {"pill_secondary_color": "red"}]
)
def test_profile_appearance_rejects_invalid_values(
    api_client: TestClient, patch: dict[str, object]
) -> None:
    alice, _, _ = register(api_client)
    assert (
        api_client.patch("/api/v1/users/me", headers=authorization(alice), json=patch).status_code
        == 422
    )
