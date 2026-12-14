from __future__ import annotations

from typing import Any
from uuid import UUID

from fastapi import APIRouter, Request, Response, status

from orbitchat.api.dependencies import (
    AuthDependency,
    RedisDependency,
    RequestIdDependency,
    SessionDependency,
    SettingsDependency,
)
from orbitchat.auth.schemas import (
    AuthResponse,
    ChangePasswordRequest,
    LoginRequest,
    RegisterRequest,
    SessionResponse,
    SessionsResponse,
)
from orbitchat.auth.service import AuthResult, AuthService, ClientMetadata
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError, ErrorEnvelope

router = APIRouter(prefix="/auth", tags=["authentication"])
ERRORS: dict[int | str, dict[str, Any]] = {
    401: {"model": ErrorEnvelope, "description": "Authentication failed"},
    422: {"model": ErrorEnvelope, "description": "Input or password policy failed"},
    429: {"model": ErrorEnvelope, "description": "Rate limit exceeded"},
    503: {"model": ErrorEnvelope, "description": "Authentication dependency unavailable"},
}


def _cookie_name(settings: Settings) -> str:
    return (
        "__Host-orbitchat_refresh" if settings.environment == "production" else "orbitchat_refresh"
    )


def _require_auth_origin(request: Request, settings: Settings) -> None:
    if settings.environment == "production" and request.headers.get("origin") not in (
        settings.allowed_origins
    ):
        raise ApiError(403, "origin_not_allowed", "Request origin is not allowed")


def _set_refresh_cookie(response: Response, token: str, settings: Settings) -> None:
    response.set_cookie(
        _cookie_name(settings),
        token,
        max_age=settings.refresh_token_ttl_seconds,
        httponly=True,
        secure=settings.environment == "production",
        samesite="none" if settings.environment == "production" else "strict",
        path="/" if settings.environment == "production" else "/api/v1/auth",
    )
    response.headers["Cache-Control"] = "no-store"
    response.headers["Pragma"] = "no-cache"


def _clear_refresh_cookie(response: Response, settings: Settings) -> None:
    response.delete_cookie(
        _cookie_name(settings),
        httponly=True,
        secure=settings.environment == "production",
        samesite="none" if settings.environment == "production" else "strict",
        path="/" if settings.environment == "production" else "/api/v1/auth",
    )


def _metadata(request: Request, device_name: str, request_id: str) -> ClientMetadata:
    return ClientMetadata(
        device_name=device_name,
        user_agent=request.headers.get("user-agent"),
        ip_address=request.client.host if request.client else "unknown",
        request_id=request_id,
    )


def _session_response(result: AuthResult) -> SessionResponse:
    device_session = result.session
    return SessionResponse(
        id=device_session.id,
        device_name=device_session.device_name,
        created_at=device_session.created_at,
        last_used_at=device_session.last_used_at,
        expires_at=device_session.expires_at,
        current=True,
    )


def _auth_response(result: AuthResult) -> AuthResponse:
    return AuthResponse(
        access_token=result.access.token,
        expires_in=result.access.expires_in,
        session=_session_response(result),
    )


@router.post(
    "/register",
    response_model=AuthResponse,
    status_code=status.HTTP_201_CREATED,
    responses={**ERRORS, 409: {"model": ErrorEnvelope, "description": "Username unavailable"}},
    operation_id="authRegister",
)
async def register(
    payload: RegisterRequest,
    request: Request,
    response: Response,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> AuthResponse:
    _require_auth_origin(request, settings)
    result = await AuthService(session, redis, settings).register(
        username=payload.username,
        display_name=payload.display_name,
        password=payload.password.get_secret_value(),
        metadata=_metadata(request, payload.device_name, request_id),
    )
    _set_refresh_cookie(response, result.refresh_token, settings)
    return _auth_response(result)


@router.post(
    "/login",
    response_model=AuthResponse,
    responses=ERRORS,
    operation_id="authLogin",
)
async def login(
    payload: LoginRequest,
    request: Request,
    response: Response,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> AuthResponse:
    _require_auth_origin(request, settings)
    result = await AuthService(session, redis, settings).login(
        username=payload.username,
        password=payload.password.get_secret_value(),
        metadata=_metadata(request, payload.device_name, request_id),
    )
    _set_refresh_cookie(response, result.refresh_token, settings)
    return _auth_response(result)


@router.post(
    "/refresh",
    response_model=AuthResponse,
    responses=ERRORS,
    operation_id="authRefresh",
    openapi_extra={"security": [{"refreshCookie": []}]},
)
async def refresh(
    request: Request,
    response: Response,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> AuthResponse:
    _require_auth_origin(request, settings)
    refresh_token = request.cookies.get(_cookie_name(settings))
    if not refresh_token:
        raise ApiError(401, "invalid_refresh_token", "Refresh token is invalid")
    result = await AuthService(session, redis, settings).refresh(
        refresh_token,
        ip_address=request.client.host if request.client else "unknown",
        request_id=request_id,
    )
    _set_refresh_cookie(response, result.refresh_token, settings)
    return _auth_response(result)


@router.post("/logout", status_code=204, responses=ERRORS, operation_id="authLogout")
async def logout(
    request: Request,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    _require_auth_origin(request, settings)
    await AuthService(session, redis, settings).logout(context, request_id)
    response = Response(status_code=204)
    _clear_refresh_cookie(response, settings)
    return response


@router.post("/logout-all", status_code=204, responses=ERRORS, operation_id="authLogoutAll")
async def logout_all(
    request: Request,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    _require_auth_origin(request, settings)
    await AuthService(session, redis, settings).logout_all(context, request_id)
    response = Response(status_code=204)
    _clear_refresh_cookie(response, settings)
    return response


@router.get(
    "/sessions",
    response_model=SessionsResponse,
    responses=ERRORS,
    operation_id="authListSessions",
)
async def list_sessions(
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
) -> SessionsResponse:
    items = await AuthService(session, redis, settings).list_sessions(context)
    return SessionsResponse(
        items=[
            SessionResponse(
                id=item.id,
                device_name=item.device_name,
                created_at=item.created_at,
                last_used_at=item.last_used_at,
                expires_at=item.expires_at,
                current=item.id == context.session.id,
            )
            for item in items
        ]
    )


@router.delete(
    "/sessions/{session_id}",
    status_code=204,
    responses={**ERRORS, 404: {"model": ErrorEnvelope, "description": "Session not found"}},
    operation_id="authTerminateSession",
)
async def terminate_session(
    session_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    await AuthService(session, redis, settings).terminate_session(context, session_id, request_id)
    response = Response(status_code=204)
    if session_id == context.session.id:
        _clear_refresh_cookie(response, settings)
    return response


@router.post(
    "/change-password",
    status_code=204,
    responses=ERRORS,
    operation_id="authChangePassword",
)
async def change_password(
    payload: ChangePasswordRequest,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    await AuthService(session, redis, settings).change_password(
        context,
        current_password=payload.current_password.get_secret_value(),
        new_password=payload.new_password.get_secret_value(),
        request_id=request_id,
    )
    return Response(status_code=204)
