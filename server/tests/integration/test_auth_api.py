from __future__ import annotations

import asyncio
from datetime import UTC, datetime, timedelta

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import func, select

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.app import create_app
from orbitchat.auth.security import PasswordManager, issue_access_token
from orbitchat.auth.service import AuthResult, AuthService
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import AccountState, DeviceSession, RefreshToken, User
from orbitchat.db.session import Database
from tests.helpers import NEW_PASSWORD, PASSWORD, authorization, register

pytestmark = pytest.mark.integration


async def test_register_stores_only_hash_and_returns_secure_cookie(
    api_client: TestClient, integration_settings: Settings
) -> None:
    access_token, refresh_token, payload = register(api_client)
    assert "refresh_token" not in payload
    assert payload["token_type"] == "Bearer"
    set_cookie = api_client.post(
        "/api/v1/auth/login",
        json={
            "username": "alice",
            "password": PASSWORD,
            "device_name": "second device",
        },
    ).headers["set-cookie"]
    assert "HttpOnly" in set_cookie
    assert "SameSite=strict" in set_cookie
    assert "Path=/api/v1/auth" in set_cookie

    me = api_client.get("/api/v1/users/me", headers=authorization(access_token))
    assert me.status_code == 200
    assert me.json()["username"] == "alice"

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            user = await session.scalar(select(User).where(User.normalized_username == "alice"))
            stored = await session.scalar(select(RefreshToken).limit(1))
            assert user is not None and user.password_hash.startswith("$argon2id$")
            assert stored is not None
            assert stored.token_hash != refresh_token.encode("ascii")
            assert len(stored.token_hash) == 32
    finally:
        await database.close()


def test_registration_conflict_and_validation_use_error_envelope(api_client: TestClient) -> None:
    register(api_client)
    conflict = api_client.post(
        "/api/v1/auth/register",
        json={
            "username": "ALICE",
            "display_name": "Another Alice",
            "password": PASSWORD,
            "device_name": "desktop",
        },
    )
    assert conflict.status_code == 409
    assert conflict.json()["error"]["code"] == "username_unavailable"
    assert "request_id" in conflict.json()["error"]

    invalid = api_client.post(
        "/api/v1/auth/register",
        json={"username": "bad name", "display_name": "Bad", "password": "short"},
    )
    assert invalid.status_code == 422
    assert invalid.json()["error"]["code"] == "validation_failed"


def test_login_resists_account_enumeration(api_client: TestClient) -> None:
    register(api_client)
    existing = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": "wrong password", "device_name": "device"},
    )
    missing = api_client.post(
        "/api/v1/auth/login",
        json={"username": "nobody", "password": "wrong password", "device_name": "device"},
    )
    assert existing.status_code == missing.status_code == 401
    assert existing.json()["error"]["code"] == missing.json()["error"]["code"]
    assert existing.json()["error"]["message"] == missing.json()["error"]["message"]


async def test_refresh_rotation_and_reuse_revoke_family(
    api_client: TestClient, integration_settings: Settings
) -> None:
    access_token, old_refresh, _ = register(api_client)
    rotated = api_client.post("/api/v1/auth/refresh")
    assert rotated.status_code == 200
    new_refresh = api_client.cookies.get("orbitchat_refresh")
    assert new_refresh is not None and new_refresh != old_refresh

    reuse = api_client.post(
        "/api/v1/auth/refresh", headers={"Cookie": f"orbitchat_refresh={old_refresh}"}
    )
    assert reuse.status_code == 401
    assert reuse.json()["error"]["code"] == "refresh_reuse_detected"
    denied = api_client.get("/api/v1/users/me", headers=authorization(access_token))
    assert denied.status_code == 401

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            device_session = await session.scalar(select(DeviceSession))
            revoked_count = await session.scalar(
                select(func.count())
                .select_from(RefreshToken)
                .where(RefreshToken.revoked_at.is_not(None))
            )
            assert device_session is not None and device_session.suspicious_reuse
            assert device_session.revoked_at is not None
            assert revoked_count == 2
    finally:
        await database.close()


async def test_simultaneous_refresh_is_serialized_and_detects_reuse(
    api_client: TestClient, integration_settings: Settings
) -> None:
    _, refresh_token, _ = register(api_client)
    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)

    async def rotate(request_id: str) -> AuthResult:
        async with database.sessions() as session:
            return await AuthService(session, redis, integration_settings).refresh(
                refresh_token,
                ip_address="concurrent-test",
                request_id=request_id,
            )

    try:
        results = await asyncio.gather(
            rotate("concurrent-refresh-1"),
            rotate("concurrent-refresh-2"),
            return_exceptions=True,
        )
        assert sum(isinstance(result, AuthResult) for result in results) == 1
        errors = [result for result in results if isinstance(result, ApiError)]
        assert len(errors) == 1
        assert errors[0].code == "refresh_reuse_detected"
        async with database.sessions() as session:
            device_session = await session.scalar(select(DeviceSession))
            assert device_session is not None and device_session.suspicious_reuse
    finally:
        await redis.close()
        await database.close()


def test_session_listing_termination_and_logout_all(api_client: TestClient) -> None:
    first_access, _, first_payload = register(api_client, device_name="first")
    second_login = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": PASSWORD, "device_name": "second"},
    )
    assert second_login.status_code == 200
    second_access = second_login.json()["access_token"]
    sessions = api_client.get("/api/v1/auth/sessions", headers=authorization(second_access)).json()[
        "items"
    ]
    assert len(sessions) == 2
    assert sum(item["current"] for item in sessions) == 1

    terminated = api_client.delete(
        f"/api/v1/auth/sessions/{first_payload['session']['id']}",
        headers=authorization(second_access),
    )
    assert terminated.status_code == 204
    assert (
        api_client.get("/api/v1/users/me", headers=authorization(first_access)).status_code == 401
    )

    logout_all = api_client.post("/api/v1/auth/logout-all", headers=authorization(second_access))
    assert logout_all.status_code == 204
    assert (
        api_client.get("/api/v1/users/me", headers=authorization(second_access)).status_code == 401
    )


def test_logout_revokes_current_session_and_clears_cookie(api_client: TestClient) -> None:
    access_token, _, _ = register(api_client)
    response = api_client.post("/api/v1/auth/logout", headers=authorization(access_token))
    assert response.status_code == 204
    assert "Max-Age=0" in response.headers["set-cookie"]
    assert (
        api_client.get("/api/v1/users/me", headers=authorization(access_token)).status_code == 401
    )


def test_password_change_revokes_other_devices_and_changes_credentials(
    api_client: TestClient,
) -> None:
    first_access, _, _ = register(api_client, device_name="first")
    second = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": PASSWORD, "device_name": "second"},
    )
    second_access = second.json()["access_token"]
    changed = api_client.post(
        "/api/v1/auth/change-password",
        headers=authorization(first_access),
        json={"current_password": PASSWORD, "new_password": NEW_PASSWORD},
    )
    assert changed.status_code == 204
    assert (
        api_client.get("/api/v1/users/me", headers=authorization(second_access)).status_code == 401
    )
    old_login = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": PASSWORD, "device_name": "third"},
    )
    assert old_login.status_code == 401
    new_login = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": NEW_PASSWORD, "device_name": "third"},
    )
    assert new_login.status_code == 200


def test_authentication_and_rate_limit_failures(
    api_client: TestClient, integration_settings: Settings
) -> None:
    unauthenticated = api_client.get("/api/v1/auth/sessions")
    assert unauthenticated.status_code == 401
    assert unauthenticated.headers["www-authenticate"] == "Bearer"

    limited_settings = integration_settings.model_copy(
        update={"auth_rate_limit_attempts": 2, "auth_rate_limit_window_seconds": 60}
    )
    with TestClient(create_app(limited_settings)) as limited_client:
        attempts = [
            limited_client.post(
                "/api/v1/auth/login",
                json={"username": "missing", "password": "wrong", "device_name": "test"},
            )
            for _ in range(3)
        ]
    assert [response.status_code for response in attempts] == [401, 401, 429]
    assert attempts[-1].json()["error"]["code"] == "rate_limit_exceeded"
    assert int(attempts[-1].headers["retry-after"]) >= 0


def test_authentication_negative_branches(
    api_client: TestClient, integration_settings: Settings, monkeypatch: pytest.MonkeyPatch
) -> None:
    access_token, _, payload = register(api_client)

    weak_registration = api_client.post(
        "/api/v1/auth/register",
        json={
            "username": "weakuser",
            "display_name": "Weak",
            "password": "weakuser-password-value",
            "device_name": "device",
        },
    )
    assert weak_registration.status_code == 422
    assert weak_registration.json()["error"]["code"] == "weak_password"

    invalid_username_login = api_client.post(
        "/api/v1/auth/login",
        json={"username": "bad name", "password": PASSWORD, "device_name": "device"},
    )
    assert invalid_username_login.status_code == 401

    api_client.cookies.clear()
    assert api_client.post("/api/v1/auth/refresh").status_code == 401
    unknown_refresh = api_client.post(
        "/api/v1/auth/refresh", headers={"Cookie": "orbitchat_refresh=unknown-token"}
    )
    assert unknown_refresh.status_code == 401

    assert (
        api_client.get(
            "/api/v1/users/me", headers={"Authorization": "Basic not-bearer"}
        ).status_code
        == 401
    )
    assert (
        api_client.get(
            "/api/v1/users/me", headers={"Authorization": "Bearer malformed"}
        ).status_code
        == 401
    )
    unknown_access = issue_access_token(uuid7(), uuid7(), integration_settings).token
    assert (
        api_client.get("/api/v1/users/me", headers=authorization(unknown_access)).status_code == 401
    )

    missing_session = api_client.delete(
        f"/api/v1/auth/sessions/{uuid7()}", headers=authorization(access_token)
    )
    assert missing_session.status_code == 404

    wrong_current = api_client.post(
        "/api/v1/auth/change-password",
        headers=authorization(access_token),
        json={"current_password": "incorrect password", "new_password": NEW_PASSWORD},
    )
    assert wrong_current.status_code == 401
    weak_new = api_client.post(
        "/api/v1/auth/change-password",
        headers=authorization(access_token),
        json={"current_password": PASSWORD, "new_password": "alice-password-is-long"},
    )
    assert weak_new.status_code == 422

    monkeypatch.setattr(PasswordManager, "needs_rehash", lambda _self, _value: True)
    rehashed = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": PASSWORD, "device_name": "rehash"},
    )
    assert rehashed.status_code == 200

    terminated_current = api_client.delete(
        f"/api/v1/auth/sessions/{payload['session']['id']}", headers=authorization(access_token)
    )
    assert terminated_current.status_code == 204
    assert "Max-Age=0" in terminated_current.headers["set-cookie"]


async def test_refresh_expiry_is_rejected(
    api_client: TestClient, integration_settings: Settings
) -> None:
    _, refresh_token, _ = register(api_client)
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            stored = await session.scalar(select(RefreshToken))
            assert stored is not None
            now = datetime.now(UTC)
            stored.created_at = now - timedelta(seconds=2)
            stored.expires_at = now - timedelta(seconds=1)
            await session.commit()
    finally:
        await database.close()
    response = api_client.post(
        "/api/v1/auth/refresh", headers={"Cookie": f"orbitchat_refresh={refresh_token}"}
    )
    assert response.status_code == 401
    assert response.json()["error"]["code"] == "invalid_refresh_token"
    reuse_after_expiry = api_client.post(
        "/api/v1/auth/refresh", headers={"Cookie": f"orbitchat_refresh={refresh_token}"}
    )
    assert reuse_after_expiry.status_code == 401
    assert reuse_after_expiry.json()["error"]["code"] == "refresh_reuse_detected"


async def test_access_checks_account_session_expiry_and_password_epoch(
    api_client: TestClient, integration_settings: Settings
) -> None:
    access_token, _, _ = register(api_client)
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            user = await session.scalar(select(User))
            device_session = await session.scalar(select(DeviceSession))
            assert user is not None and device_session is not None
            user.state = AccountState.DISABLED
            await session.commit()
        assert (
            api_client.get("/api/v1/users/me", headers=authorization(access_token)).status_code
            == 401
        )
        disabled_login = api_client.post(
            "/api/v1/auth/login",
            json={"username": "alice", "password": PASSWORD, "device_name": "disabled"},
        )
        assert disabled_login.status_code == 401

        async with database.sessions() as session:
            user = await session.scalar(select(User))
            device_session = await session.scalar(select(DeviceSession))
            assert user is not None and device_session is not None
            user.state = AccountState.ACTIVE
            now = datetime.now(UTC)
            device_session.created_at = now - timedelta(seconds=10)
            device_session.expires_at = now - timedelta(seconds=1)
            await session.commit()
        assert (
            api_client.get("/api/v1/users/me", headers=authorization(access_token)).status_code
            == 401
        )

        async with database.sessions() as session:
            user = await session.scalar(select(User))
            device_session = await session.scalar(select(DeviceSession))
            assert user is not None and device_session is not None
            device_session.expires_at = datetime.now(UTC) + timedelta(days=1)
            user.password_changed_at = datetime.now(UTC) + timedelta(seconds=1)
            await session.commit()
        assert (
            api_client.get("/api/v1/users/me", headers=authorization(access_token)).status_code
            == 401
        )
    finally:
        await database.close()


@pytest.mark.parametrize(
    "inactive_state", ["session_expired", "session_revoked", "account_disabled"]
)
async def test_refresh_rejects_inactive_session_or_account(
    inactive_state: str, api_client: TestClient, integration_settings: Settings
) -> None:
    _, refresh_token, _ = register(api_client)
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            user = await session.scalar(select(User))
            device_session = await session.scalar(select(DeviceSession))
            assert user is not None and device_session is not None
            now = datetime.now(UTC)
            if inactive_state == "session_expired":
                device_session.created_at = now - timedelta(seconds=10)
                device_session.expires_at = now - timedelta(seconds=1)
            elif inactive_state == "session_revoked":
                device_session.revoked_at = now
            else:
                user.state = AccountState.DISABLED
            await session.commit()
    finally:
        await database.close()
    response = api_client.post(
        "/api/v1/auth/refresh", headers={"Cookie": f"orbitchat_refresh={refresh_token}"}
    )
    assert response.status_code == 401
    assert response.json()["error"]["code"] == "invalid_refresh_token"
