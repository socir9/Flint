from __future__ import annotations

from fastapi.testclient import TestClient

PASSWORD = "correct horse battery staple"
NEW_PASSWORD = "new battery staple remains correct"


def register(
    client: TestClient,
    username: str = "alice",
    *,
    password: str = PASSWORD,
    device_name: str = "test laptop",
) -> tuple[str, str, dict[str, object]]:
    response = client.post(
        "/api/v1/auth/register",
        json={
            "username": username,
            "display_name": username.title(),
            "password": password,
            "device_name": device_name,
        },
    )
    assert response.status_code == 201, response.text
    payload = response.json()
    refresh_token = client.cookies.get("orbitchat_refresh")
    assert refresh_token is not None
    return str(payload["access_token"]), refresh_token, payload


def authorization(access_token: str) -> dict[str, str]:
    return {"Authorization": f"Bearer {access_token}"}
