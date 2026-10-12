from __future__ import annotations

from typing import Any
from uuid import UUID

from fastapi import APIRouter, Query

from orbitchat.api.dependencies import (
    AuthDependency,
    RequestIdDependency,
    SessionDependency,
    SettingsDependency,
)
from orbitchat.core.errors import ErrorEnvelope
from orbitchat.users.schemas import (
    PublicUserProfileResponse,
    UpdateMeRequest,
    UserProfileResponse,
    UserResponse,
    UserSearchResponse,
)
from orbitchat.users.service import UserService

router = APIRouter(prefix="/users", tags=["users"])
AUTH_ERRORS: dict[int | str, dict[str, Any]] = {
    401: {"model": ErrorEnvelope, "description": "Authentication required"}
}


@router.get(
    "/me", response_model=UserProfileResponse, responses=AUTH_ERRORS, operation_id="usersGetMe"
)
async def get_me(
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> UserProfileResponse:
    return await UserService(session, settings).get_me(context)


@router.patch(
    "/me",
    response_model=UserProfileResponse,
    responses={**AUTH_ERRORS, 422: {"model": ErrorEnvelope, "description": "Invalid profile"}},
    operation_id="usersUpdateMe",
)
async def update_me(
    payload: UpdateMeRequest,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> UserProfileResponse:
    return await UserService(session, settings).update_me(context, payload, request_id)


@router.get(
    "/search",
    response_model=UserSearchResponse,
    responses={**AUTH_ERRORS, 400: {"model": ErrorEnvelope}, 422: {"model": ErrorEnvelope}},
    operation_id="usersSearch",
)
async def search_users(
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    q: str = Query(min_length=2, max_length=32),
    limit: int = Query(default=25, ge=1, le=50),
    cursor: str | None = Query(default=None, max_length=512),
) -> UserSearchResponse:
    result = await UserService(session, settings).search_users(
        context.user.id, q, limit=limit, cursor=cursor
    )
    return UserSearchResponse(items=result.items, next_cursor=result.next_cursor)


@router.get(
    "/{user_id}/profile",
    response_model=PublicUserProfileResponse,
    responses={**AUTH_ERRORS, 404: {"model": ErrorEnvelope, "description": "User not found"}},
    operation_id="usersGetPublicProfile",
)
async def get_public_profile(
    user_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> PublicUserProfileResponse:
    return await UserService(session, settings).get_public_profile(context.user.id, user_id)


@router.get(
    "/{user_id}",
    response_model=UserResponse,
    responses={**AUTH_ERRORS, 404: {"model": ErrorEnvelope, "description": "User not found"}},
    operation_id="usersGet",
)
async def get_user(
    user_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> UserResponse:
    return await UserService(session, settings).get_user(context.user.id, user_id)
