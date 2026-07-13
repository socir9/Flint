from __future__ import annotations

import asyncio
import base64
import hashlib
import hmac
import re
import secrets
import unicodedata
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from typing import Any
from uuid import UUID

import jwt
from argon2 import PasswordHasher
from argon2.exceptions import InvalidHashError, VerificationError, VerifyMismatchError
from pydantic import BaseModel, ConfigDict, ValidationError

from orbitchat.config import Settings
from orbitchat.core.ids import uuid7

_USERNAME_PATTERN = re.compile(r"^[A-Za-z0-9_.]+$")
_DUMMY_PASSWORD_HASH = (
    "$argon2id$v=19$m=65536,t=3,p=4$KYR6+BaL61yw5pme79kjsA$"
    "dMj9EDb0a7AW9a5qfDgJ1Q8AFLeEv0/f4FuwB+WvQkk"
)


class TokenError(ValueError):
    pass


class AccessClaims(BaseModel):
    model_config = ConfigDict(extra="forbid")

    iss: str
    aud: str
    sub: UUID
    sid: UUID
    jti: UUID
    iat: int
    nbf: int
    exp: int
    typ: str
    ver: int


@dataclass(frozen=True, slots=True)
class IssuedAccessToken:
    token: str
    expires_in: int


class PasswordManager:
    def __init__(self) -> None:
        self._hasher = PasswordHasher()

    @staticmethod
    def validate_password(password: str, normalized_username: str | None = None) -> None:
        encoded_length = len(password.encode("utf-8"))
        if encoded_length < 12 or encoded_length > 1024:
            raise ValueError("password_length")
        if normalized_username and normalized_username in password.casefold():
            raise ValueError("password_contains_username")

    async def hash(self, password: str) -> str:
        return await asyncio.to_thread(self._hasher.hash, password)

    async def verify(self, password_hash: str | None, password: str) -> bool:
        candidate_hash = password_hash or _DUMMY_PASSWORD_HASH
        try:
            return bool(await asyncio.to_thread(self._hasher.verify, candidate_hash, password))
        except (VerifyMismatchError, VerificationError, InvalidHashError):
            return False

    def needs_rehash(self, password_hash: str) -> bool:
        return bool(self._hasher.check_needs_rehash(password_hash))


def normalize_username(username: str) -> tuple[str, str]:
    display = unicodedata.normalize("NFKC", username).strip()
    normalized = display.casefold()
    if not 3 <= len(display) <= 32 or not _USERNAME_PATTERN.fullmatch(display):
        raise ValueError("invalid_username")
    return display, normalized


def issue_access_token(
    user_id: UUID, session_id: UUID, settings: Settings, now: datetime | None = None
) -> IssuedAccessToken:
    issued_at = now or datetime.now(UTC)
    expires_at = issued_at + timedelta(seconds=settings.access_token_ttl_seconds)
    claims: dict[str, Any] = {
        "iss": settings.jwt_issuer,
        "aud": settings.jwt_audience,
        "sub": str(user_id),
        "sid": str(session_id),
        "jti": str(uuid7()),
        "iat": int(issued_at.timestamp()),
        "nbf": int(issued_at.timestamp()),
        "exp": int(expires_at.timestamp()),
        "typ": "access",
        "ver": 1,
    }
    token = jwt.encode(claims, settings.jwt_secret.get_secret_value(), algorithm="HS256")
    return IssuedAccessToken(token=token, expires_in=settings.access_token_ttl_seconds)


def decode_access_token(token: str, settings: Settings) -> AccessClaims:
    try:
        raw = jwt.decode(
            token,
            settings.jwt_secret.get_secret_value(),
            algorithms=["HS256"],
            audience=settings.jwt_audience,
            issuer=settings.jwt_issuer,
            leeway=settings.token_clock_skew_seconds,
            options={
                "require": ["iss", "aud", "sub", "sid", "jti", "iat", "nbf", "exp", "typ", "ver"]
            },
        )
        claims = AccessClaims.model_validate(raw)
    except (jwt.PyJWTError, ValidationError, ValueError) as exc:
        raise TokenError("invalid_access_token") from exc
    if claims.typ != "access" or claims.ver != 1:
        raise TokenError("invalid_access_token")
    return claims


def generate_refresh_token() -> str:
    return base64.urlsafe_b64encode(secrets.token_bytes(48)).rstrip(b"=").decode("ascii")


def hash_refresh_token(token: str) -> bytes:
    return hashlib.sha256(token.encode("ascii")).digest()


def privacy_hash(value: str, settings: Settings) -> bytes:
    return hmac.digest(
        settings.privacy_hmac_secret.get_secret_value().encode("utf-8"),
        value.encode("utf-8"),
        "sha256",
    )


def constant_time_equal(left: str, right: str) -> bool:
    return hmac.compare_digest(left.encode("utf-8"), right.encode("utf-8"))
