from __future__ import annotations

from typing import Any
from uuid import UUID

from fastapi import APIRouter, Request, Response, status

from orbitchat.adapters.livekit import LiveKitWebhookError
from orbitchat.api.dependencies import (
    AuthDependency,
    LiveKitDependency,
    RedisDependency,
    RequestIdDependency,
    SessionDependency,
    SettingsDependency,
)
from orbitchat.core.errors import ApiError, ErrorEnvelope
from orbitchat.media.calls import (
    DirectCallCommand,
    DirectCallResponse,
    DirectCallService,
    DirectCallsResponse,
)
from orbitchat.media.schemas import MediaTokenRequest, MediaTokenResponse
from orbitchat.media.service import MediaService

router = APIRouter(prefix="/media", tags=["media"])
TOKEN_ERRORS: dict[int | str, dict[str, Any]] = {
    401: {"model": ErrorEnvelope, "description": "Authentication required"},
    403: {"model": ErrorEnvelope, "description": "Media permission denied"},
    404: {"model": ErrorEnvelope, "description": "Media resource not found"},
    422: {"model": ErrorEnvelope, "description": "Media token request invalid"},
    429: {"model": ErrorEnvelope, "description": "Media token rate limit exceeded"},
    503: {"model": ErrorEnvelope, "description": "Media authorization unavailable"},
}
WEBHOOK_EXAMPLE = {
    "event": "participant_joined",
    "id": "EV_example",
    "createdAt": 1783944000,
    "room": {"name": "oc_v1_dm_019f5b20000070008000000000000020"},
    "participant": {
        "identity": ("oc_u_019f5b20000070008000000000000001_s_019f5b20000070008000000000000002")
    },
}


def _service(
    session: SessionDependency,
    redis: RedisDependency,
    livekit: LiveKitDependency,
    settings: SettingsDependency,
) -> MediaService:
    return MediaService(session, redis, livekit, settings)


@router.get(
    "/direct-calls",
    response_model=DirectCallsResponse,
    responses=TOKEN_ERRORS,
    operation_id="directCallsList",
)
async def list_direct_calls(
    context: AuthDependency, session: SessionDependency, settings: SettingsDependency
) -> DirectCallsResponse:
    return await DirectCallService(session, settings).list(context.user.id)


@router.post(
    "/direct-calls/{conversation_id}",
    response_model=DirectCallResponse,
    responses={**TOKEN_ERRORS, 409: {"model": ErrorEnvelope}},
    operation_id="directCallsCommand",
)
async def direct_call_command(
    request: Request,
    conversation_id: UUID,
    payload: DirectCallCommand,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> DirectCallResponse:
    request.state.operation_phase = f"call_{payload.action}"
    return await DirectCallService(session, settings).command(
        context.user.id, conversation_id, payload
    )


@router.post(
    "/token",
    response_model=MediaTokenResponse,
    status_code=status.HTTP_201_CREATED,
    responses=TOKEN_ERRORS,
    operation_id="mediaCreateToken",
)
async def create_media_token(
    request: Request,
    payload: MediaTokenRequest,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    livekit: LiveKitDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> MediaTokenResponse:
    request.state.operation_phase = "media_token"
    request.state.publish_source_count = len(payload.publish_sources)
    return await _service(session, redis, livekit, settings).issue_token(
        context, payload, request_id
    )


@router.post(
    "/webhooks/livekit",
    status_code=status.HTTP_204_NO_CONTENT,
    responses={
        400: {"model": ErrorEnvelope, "description": "Malformed webhook payload"},
        401: {"model": ErrorEnvelope, "description": "Webhook authentication failed"},
        413: {"model": ErrorEnvelope, "description": "Webhook payload too large"},
        415: {"model": ErrorEnvelope, "description": "Webhook content type unsupported"},
    },
    operation_id="mediaReceiveLiveKitWebhook",
    openapi_extra={
        "requestBody": {
            "required": True,
            "content": {
                "application/webhook+json": {
                    "schema": {"type": "object", "additionalProperties": True},
                    "example": WEBHOOK_EXAMPLE,
                }
            },
        }
    },
)
async def receive_livekit_webhook(
    request: Request,
    session: SessionDependency,
    redis: RedisDependency,
    livekit: LiveKitDependency,
    settings: SettingsDependency,
) -> Response:
    content_type = request.headers.get("content-type", "").partition(";")[0].strip().casefold()
    if content_type != "application/webhook+json":
        raise ApiError(415, "unsupported_webhook_content_type", "Webhook content type is invalid")
    body = bytearray()
    async for chunk in request.stream():
        body.extend(chunk)
        if len(body) > settings.livekit_webhook_max_bytes:
            raise ApiError(413, "webhook_too_large", "Webhook payload is too large")
    try:
        raw_body = body.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise ApiError(400, "invalid_livekit_webhook", "LiveKit webhook is invalid") from exc
    try:
        event = livekit.receive_webhook(raw_body, request.headers.get("authorization", ""))
    except LiveKitWebhookError as exc:
        raise ApiError(
            401, "invalid_livekit_webhook", "LiveKit webhook authentication failed"
        ) from exc
    await _service(session, redis, livekit, settings).process_webhook(event)
    return Response(status_code=status.HTTP_204_NO_CONTENT)
