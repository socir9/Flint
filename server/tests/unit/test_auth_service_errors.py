from __future__ import annotations

from datetime import UTC, datetime, timedelta
from typing import Any, cast

import pytest
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.auth.security import AccessClaims, PasswordManager
from orbitchat.auth.service import AuthContext, AuthService, ClientMetadata
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import AccountState, DeviceSession, User


class AllowedRedis:
    async def rate_limit(self, _key: str, _limit: int, _window: int) -> tuple[bool, int]:
        return True, 0


class FailingRedis:
    async def rate_limit(self, _key: str, _limit: int, _window: int) -> tuple[bool, int]:
        raise OSError("redis unavailable")


class FakePasswords:
    @staticmethod
    def validate_password(_password: str, _username: str | None = None) -> None:
        return None

    async def hash(self, _password: str) -> str:
        return "$argon2id$fake"

    async def verify(self, _password_hash: str | None, _password: str) -> bool:
        return True

    @staticmethod
    def needs_rehash(_password_hash: str) -> bool:
        return False


class FakeSession:
    def __init__(
        self,
        *,
        scalar_result: object | None = None,
        flush_error: IntegrityError | None = None,
        commit_error: IntegrityError | None = None,
    ) -> None:
        self.scalar_result = scalar_result
        self.flush_error = flush_error
        self.commit_error = commit_error
        self.rollback_calls = 0

    async def scalar(self, _statement: object) -> Any:
        return self.scalar_result

    def add(self, _value: object) -> None:
        return None

    def add_all(self, _values: list[object]) -> None:
        return None

    async def flush(self) -> None:
        if self.flush_error is not None:
            raise self.flush_error

    async def commit(self) -> None:
        if self.commit_error is not None:
            raise self.commit_error

    async def rollback(self) -> None:
        self.rollback_calls += 1


def integrity_error(message: str) -> IntegrityError:
    return IntegrityError("INSERT", {}, Exception(message))


def service(
    session: FakeSession,
    redis: AllowedRedis | FailingRedis | None = None,
) -> AuthService:
    return AuthService(
        cast(AsyncSession, session),
        cast(RedisAdapter, redis or AllowedRedis()),
        Settings(environment="test"),
        cast(PasswordManager, FakePasswords()),
    )


def metadata() -> ClientMetadata:
    return ClientMetadata(
        device_name="test",
        user_agent=None,
        ip_address="127.0.0.1",
        request_id="unit-test-request",
    )


def auth_context() -> AuthContext:
    now = datetime.now(UTC)
    user_id = uuid7()
    session_id = uuid7()
    user = User(
        id=user_id,
        username="alice",
        normalized_username="alice",
        display_name="Alice",
        password_hash="$argon2id$fake",
        state=AccountState.ACTIVE,
        created_at=now,
        updated_at=now,
    )
    device_session = DeviceSession(
        id=session_id,
        user_id=user_id,
        token_family_id=uuid7(),
        device_name="test",
        created_at=now,
        last_used_at=now,
        expires_at=now + timedelta(days=1),
        suspicious_reuse=False,
    )
    claims = AccessClaims(
        iss="orbitchat-api",
        aud="orbitchat-desktop",
        sub=user_id,
        sid=session_id,
        jti=uuid7(),
        iat=int(now.timestamp()),
        nbf=int(now.timestamp()),
        exp=int((now + timedelta(minutes=15)).timestamp()),
        typ="access",
        ver=1,
    )
    return AuthContext(user=user, session=device_session, claims=claims)


async def test_rate_limiter_failure_fails_authentication_closed() -> None:
    auth = service(FakeSession(), FailingRedis())
    with pytest.raises(ApiError) as error:
        await auth.login(username="alice", password="anything", metadata=metadata())
    assert error.value.status_code == 503
    assert error.value.code == "rate_limiter_unavailable"


@pytest.mark.parametrize(
    ("failure_message", "expected_code"),
    [
        ("uq_users_normalized_username", "username_unavailable"),
        ("some other constraint", "registration_failed"),
    ],
)
async def test_register_translates_flush_integrity_errors(
    failure_message: str, expected_code: str
) -> None:
    fake = FakeSession(flush_error=integrity_error(failure_message))
    with pytest.raises(ApiError) as error:
        await service(fake).register(
            username="alice",
            display_name="Alice",
            password="correct horse battery staple",
            metadata=metadata(),
        )
    assert error.value.code == expected_code
    assert fake.rollback_calls == 1


@pytest.mark.parametrize(
    ("failure_message", "expected_code"),
    [
        ("uq_users_normalized_username", "username_unavailable"),
        ("some other constraint", "registration_failed"),
    ],
)
async def test_register_translates_commit_integrity_errors(
    failure_message: str, expected_code: str
) -> None:
    fake = FakeSession(commit_error=integrity_error(failure_message))
    with pytest.raises(ApiError) as error:
        await service(fake).register(
            username="alice",
            display_name="Alice",
            password="correct horse battery staple",
            metadata=metadata(),
        )
    assert error.value.code == expected_code
    assert fake.rollback_calls == 1


async def test_logout_rejects_a_context_whose_session_disappeared() -> None:
    with pytest.raises(ApiError) as error:
        await service(FakeSession(scalar_result=None)).logout(auth_context(), "request")
    assert error.value.code == "invalid_access_token"


async def test_terminate_missing_session_is_not_found() -> None:
    with pytest.raises(ApiError) as error:
        await service(FakeSession(scalar_result=None)).terminate_session(
            auth_context(), uuid7(), "request"
        )
    assert error.value.code == "session_not_found"


async def test_password_change_rejects_a_context_whose_user_disappeared() -> None:
    with pytest.raises(ApiError) as error:
        await service(FakeSession(scalar_result=None)).change_password(
            auth_context(),
            current_password="current password",
            new_password="new password that is long enough",
            request_id="request",
        )
    assert error.value.code == "invalid_access_token"
