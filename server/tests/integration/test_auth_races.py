from __future__ import annotations

import asyncio

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.api.dependencies import authenticate_access_claims
from orbitchat.auth.security import PasswordManager, decode_access_token
from orbitchat.auth.service import AuthService, ClientMetadata
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import User
from orbitchat.db.session import Database
from tests.helpers import NEW_PASSWORD, PASSWORD, register

pytestmark = pytest.mark.integration


async def test_password_change_rechecks_credentials_after_a_competing_change(
    api_client: TestClient, integration_settings: Settings
) -> None:
    first_token, _, _ = register(api_client)
    second = api_client.post(
        "/api/v1/auth/login",
        json={"username": "alice", "password": PASSWORD, "device_name": "other device"},
    )
    assert second.status_code == 200
    second_token = second.json()["access_token"]
    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    try:
        async with database.sessions() as first, database.sessions() as stale:
            first_context = await authenticate_access_claims(
                decode_access_token(first_token, integration_settings), first
            )
            stale_context = await authenticate_access_claims(
                decode_access_token(second_token, integration_settings), stale
            )
            # Both requests authenticated before the first change committed.
            await AuthService(first, redis, integration_settings).change_password(
                first_context,
                current_password=PASSWORD,
                new_password=NEW_PASSWORD,
                request_id="first-password-change",
            )
            with pytest.raises(ApiError) as error:
                await AuthService(stale, redis, integration_settings).change_password(
                    stale_context,
                    current_password=PASSWORD,
                    new_password="another sufficiently long passphrase",
                    request_id="stale-password-change",
                )
            assert error.value.status_code == 401
            assert error.value.code == "invalid_credentials"
        async with database.sessions() as session:
            user = await session.scalar(select(User).where(User.normalized_username == "alice"))
            assert user is not None
            assert await PasswordManager().verify(user.password_hash, NEW_PASSWORD)
    finally:
        await redis.close()
        await database.close()


@pytest.mark.parametrize("rehash", [False, True])
async def test_login_cannot_use_password_verified_before_a_password_change(
    api_client: TestClient, integration_settings: Settings, rehash: bool
) -> None:
    token, _, _ = register(api_client)
    checked = asyncio.Event()
    resume = asyncio.Event()

    class PausingPasswords(PasswordManager):
        async def verify(self, password_hash: str | None, password: str) -> bool:
            valid = await super().verify(password_hash, password)
            checked.set()
            await resume.wait()
            return valid

        def needs_rehash(self, _password_hash: str) -> bool:
            return rehash

    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    try:
        async with database.sessions() as login, database.sessions() as changing:
            context = await authenticate_access_claims(
                decode_access_token(token, integration_settings), changing
            )
            logging_in = asyncio.create_task(
                AuthService(login, redis, integration_settings, PausingPasswords()).login(
                    username="alice",
                    password=PASSWORD,
                    metadata=ClientMetadata("pending login", None, "127.0.0.1", "login-race"),
                )
            )
            try:
                await asyncio.wait_for(checked.wait(), timeout=5)
                await AuthService(changing, redis, integration_settings).change_password(
                    context,
                    current_password=PASSWORD,
                    new_password=NEW_PASSWORD,
                    request_id="change-during-login",
                )
                resume.set()
                with pytest.raises(ApiError) as error:
                    await asyncio.wait_for(logging_in, timeout=10)
                assert error.value.status_code == 401
                assert error.value.code == "invalid_credentials"
            finally:
                resume.set()
                if not logging_in.done():
                    logging_in.cancel()
                await asyncio.gather(logging_in, return_exceptions=True)
        async with database.sessions() as session:
            user = await session.scalar(select(User).where(User.normalized_username == "alice"))
            assert user is not None
            assert await PasswordManager().verify(user.password_hash, NEW_PASSWORD)
    finally:
        await redis.close()
        await database.close()


def test_non_ascii_refresh_cookie_returns_authentication_error(api_client: TestClient) -> None:
    # Quoted Cookie octal syntax is ASCII on the wire and decodes to U+00E9.
    response = api_client.post(
        "/api/v1/auth/refresh", headers={"Cookie": r'orbitchat_refresh="\351"'}
    )
    assert response.status_code == 401
    assert response.json()["error"]["code"] == "invalid_refresh_token"
