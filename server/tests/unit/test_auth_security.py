from __future__ import annotations

from datetime import UTC, datetime, timedelta

import jwt
import pytest
from pydantic import ValidationError

from orbitchat.auth.schemas import LoginRequest, RegisterRequest
from orbitchat.auth.security import (
    PasswordManager,
    TokenError,
    constant_time_equal,
    decode_access_token,
    generate_refresh_token,
    hash_refresh_token,
    issue_access_token,
    normalize_username,
    privacy_hash,
)
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7


def test_normalize_username_applies_nfkc_and_casefold() -> None:
    display, normalized = normalize_username("  Alice.Example  ")
    assert display == "Alice.Example"
    assert normalized == "alice.example"


@pytest.mark.parametrize("username", ["ab", "name with space", "name/route", "x" * 33])
def test_normalize_username_rejects_unsafe_values(username: str) -> None:
    with pytest.raises(ValueError, match="invalid_username"):
        normalize_username(username)


@pytest.mark.parametrize(
    ("password", "username", "reason"),
    [
        ("too-short", None, "password_length"),
        ("alice-password-is-long", "alice", "password_contains_username"),
        ("x" * 1025, None, "password_length"),
    ],
)
def test_password_policy(password: str, username: str | None, reason: str) -> None:
    with pytest.raises(ValueError, match=reason):
        PasswordManager.validate_password(password, username)


async def test_argon2id_password_hash_and_generic_verification() -> None:
    manager = PasswordManager()
    password_hash = await manager.hash("correct horse battery staple")
    assert password_hash.startswith("$argon2id$")
    assert await manager.verify(password_hash, "correct horse battery staple")
    assert not await manager.verify(password_hash, "incorrect password")
    assert not await manager.verify(None, "incorrect password")
    assert not manager.needs_rehash(password_hash)


def test_access_token_round_trip_and_claims() -> None:
    settings = Settings(environment="test", jwt_secret="unit-test-secret-that-is-at-least-32-bytes")
    user_id = uuid7()
    session_id = uuid7()
    issued = issue_access_token(user_id, session_id, settings)
    claims = decode_access_token(issued.token, settings)
    assert claims.sub == user_id
    assert claims.sid == session_id
    assert claims.typ == "access"
    assert claims.ver == 1
    assert issued.expires_in == settings.access_token_ttl_seconds


def test_access_token_rejects_wrong_secret_expiry_and_type() -> None:
    settings = Settings(environment="test", jwt_secret="correct-secret-that-is-at-least-32-bytes")
    issued = issue_access_token(uuid7(), uuid7(), settings)
    with pytest.raises(TokenError):
        decode_access_token(
            issued.token,
            Settings(environment="test", jwt_secret="different-secret-that-is-at-least-32-bytes"),
        )

    expired = issue_access_token(
        uuid7(),
        uuid7(),
        settings,
        datetime.now(UTC) - timedelta(seconds=settings.access_token_ttl_seconds + 301),
    )
    with pytest.raises(TokenError):
        decode_access_token(expired.token, settings)

    raw = jwt.decode(
        issued.token,
        settings.jwt_secret.get_secret_value(),
        algorithms=["HS256"],
        audience=settings.jwt_audience,
        issuer=settings.jwt_issuer,
    )
    raw["typ"] = "refresh"
    wrong_type = jwt.encode(raw, settings.jwt_secret.get_secret_value(), algorithm="HS256")
    with pytest.raises(TokenError):
        decode_access_token(wrong_type, settings)


def test_refresh_tokens_are_random_hashable_and_not_stored_as_plaintext() -> None:
    first = generate_refresh_token()
    second = generate_refresh_token()
    assert first != second
    assert len(first) == 64
    assert hash_refresh_token(first) != first.encode("ascii")
    assert len(hash_refresh_token(first)) == 32


def test_privacy_hash_and_constant_time_comparison() -> None:
    settings = Settings(environment="test", privacy_hmac_secret="privacy-test-secret")
    assert privacy_hash("same", settings) == privacy_hash("same", settings)
    assert privacy_hash("same", settings) != privacy_hash("different", settings)
    assert constant_time_equal("matching", "matching")
    assert not constant_time_equal("matching", "different")


@pytest.mark.parametrize(
    "payload",
    [
        {
            "username": "valid",
            "display_name": "   ",
            "password": "long enough password",
            "device_name": "device",
        },
        {
            "username": "valid",
            "display_name": "Valid",
            "password": "long enough password",
            "device_name": "   ",
        },
    ],
)
def test_register_schema_rejects_blank_required_text(payload: dict[str, str]) -> None:
    with pytest.raises(ValidationError):
        RegisterRequest.model_validate(payload)


def test_login_schema_rejects_blank_device_name() -> None:
    with pytest.raises(ValidationError):
        LoginRequest(username="valid", password="password", device_name="   ")
