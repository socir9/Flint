from __future__ import annotations

from collections.abc import AsyncIterator
from datetime import UTC, datetime
from typing import Annotated, cast

from fastapi import Depends, Request
from fastapi.security import HTTPAuthorizationCredentials, HTTPBearer
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.adapters.redis import RedisAdapter
from orbitchat.adapters.storage import StorageAdapter
from orbitchat.auth.security import AccessClaims, TokenError, decode_access_token
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import AccountState, DeviceSession, User
from orbitchat.resources import ApplicationResources
from orbitchat.uploads.scanner import MalwareScanner

bearer = HTTPBearer(auto_error=False, scheme_name="bearerAuth")


def get_settings(request: Request) -> Settings:
    return cast(Settings, request.app.state.settings)


def get_resources(request: Request) -> ApplicationResources:
    return cast(ApplicationResources, request.app.state.resources)


async def get_session(request: Request) -> AsyncIterator[AsyncSession]:
    resources = get_resources(request)
    async with resources.database.sessions() as session:
        yield session


def get_redis(request: Request) -> RedisAdapter:
    return get_resources(request).redis


def get_storage(request: Request) -> StorageAdapter:
    return get_resources(request).storage


def get_scanner(request: Request) -> MalwareScanner:
    return get_resources(request).scanner


def get_livekit(request: Request) -> LiveKitAdapter:
    return get_resources(request).livekit


def get_request_id(request: Request) -> str:
    return str(request.state.request_id)


SessionDependency = Annotated[AsyncSession, Depends(get_session)]
SettingsDependency = Annotated[Settings, Depends(get_settings)]
RedisDependency = Annotated[RedisAdapter, Depends(get_redis)]
StorageDependency = Annotated[StorageAdapter, Depends(get_storage)]
ScannerDependency = Annotated[MalwareScanner, Depends(get_scanner)]
LiveKitDependency = Annotated[LiveKitAdapter, Depends(get_livekit)]
RequestIdDependency = Annotated[str, Depends(get_request_id)]


async def authenticate_access_token(
    token: str,
    session: SessionDependency,
    settings: SettingsDependency,
) -> AuthContext:
    authentication_error = ApiError(
        401,
        "authentication_required",
        "Authentication is required",
        headers={"WWW-Authenticate": "Bearer"},
    )
    try:
        claims = decode_access_token(token, settings)
    except TokenError as exc:
        raise authentication_error from exc
    return await authenticate_access_claims(claims, session)


async def authenticate_access_claims(claims: AccessClaims, session: AsyncSession) -> AuthContext:
    """Revalidate current account/session state without extending the JWT lifetime."""
    authentication_error = ApiError(
        401,
        "authentication_required",
        "Authentication is required",
        headers={"WWW-Authenticate": "Bearer"},
    )
    row = (
        await session.execute(
            select(User, DeviceSession)
            .join(DeviceSession, DeviceSession.user_id == User.id)
            .where(User.id == claims.sub, DeviceSession.id == claims.sid)
        )
    ).one_or_none()
    if row is None:
        raise authentication_error
    user, device_session = row
    now = datetime.now(UTC)
    password_invalidates_token = user.password_changed_at is not None and claims.iat < int(
        user.password_changed_at.timestamp()
    )
    if (
        user.state is not AccountState.ACTIVE
        or device_session.revoked_at is not None
        or device_session.expires_at <= now
        or password_invalidates_token
    ):
        raise authentication_error
    return AuthContext(user=user, session=device_session, claims=claims)


async def get_auth_context(
    credentials: Annotated[HTTPAuthorizationCredentials | None, Depends(bearer)],
    session: SessionDependency,
    settings: SettingsDependency,
) -> AuthContext:
    if credentials is None or credentials.scheme.casefold() != "bearer":
        raise ApiError(
            401,
            "authentication_required",
            "Authentication is required",
            headers={"WWW-Authenticate": "Bearer"},
        )
    return await authenticate_access_token(credentials.credentials, session, settings)


AuthDependency = Annotated[AuthContext, Depends(get_auth_context)]
