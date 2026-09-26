from __future__ import annotations

from typing import Annotated, Any
from uuid import UUID

from fastapi import APIRouter, Header, Query, Response, status

from orbitchat.api.dependencies import (
    AuthDependency,
    RequestIdDependency,
    SessionDependency,
    SettingsDependency,
)
from orbitchat.core.errors import ErrorEnvelope
from orbitchat.messages.schemas import (
    MessageCreate,
    MessageResponse,
    MessagesResponse,
    MessageUpdate,
    ReactionCreate,
    ReactionResponse,
    ReactionUsersResponse,
    ReadStateResponse,
    ReadStateUpdate,
    UnreadStateResponse,
)
from orbitchat.messages.service import MessageService

router = APIRouter()
ERRORS: dict[int | str, dict[str, Any]] = {
    400: {"model": ErrorEnvelope, "description": "Invalid pagination cursor"},
    401: {"model": ErrorEnvelope, "description": "Authentication required"},
    403: {"model": ErrorEnvelope, "description": "Message authorization denied"},
    404: {"model": ErrorEnvelope, "description": "Message or target not found"},
    409: {"model": ErrorEnvelope, "description": "Idempotency or message-state conflict"},
    422: {"model": ErrorEnvelope, "description": "Input validation failed"},
}
IdempotencyKey = Annotated[
    str,
    Header(
        alias="Idempotency-Key",
        min_length=1,
        max_length=128,
        description="Stable key reused only for an exact retry in this target scope",
    ),
]
PageLimit = Annotated[int, Query(ge=1, le=100)]
CREATE_RESPONSES: dict[int | str, dict[str, Any]] = {
    **ERRORS,
    200: {"model": MessageResponse, "description": "Exact idempotent replay"},
}


@router.get(
    "/direct-conversations/{conversation_id}/messages",
    response_model=MessagesResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="directMessagesList",
)
async def list_direct_messages(
    conversation_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: PageLimit = 50,
    cursor: str | None = None,
) -> MessagesResponse:
    service = MessageService(session, settings)
    scope = await service.direct_scope(context.user.id, conversation_id, interactive=False)
    return await service.list(scope, limit=limit, cursor=cursor)


@router.post(
    "/direct-conversations/{conversation_id}/messages",
    response_model=MessageResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["messages"],
    responses=CREATE_RESPONSES,
    operation_id="directMessagesCreate",
)
async def create_direct_message(
    conversation_id: UUID,
    payload: MessageCreate,
    idempotency_key: IdempotencyKey,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
    response: Response,
) -> MessageResponse:
    service = MessageService(session, settings)
    scope = await service.direct_scope(context.user.id, conversation_id, interactive=True)
    result = await service.create(context, scope, payload, idempotency_key, request_id)
    response.status_code = status.HTTP_201_CREATED if result.created else status.HTTP_200_OK
    return result.message


@router.get(
    "/channels/{channel_id}/messages",
    response_model=MessagesResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="channelMessagesList",
)
async def list_channel_messages(
    channel_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: PageLimit = 50,
    cursor: str | None = None,
) -> MessagesResponse:
    service = MessageService(session, settings)
    scope = await service.channel_scope(context.user.id, channel_id, interactive=False)
    return await service.list(scope, limit=limit, cursor=cursor)


@router.post(
    "/channels/{channel_id}/messages",
    response_model=MessageResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["messages"],
    responses=CREATE_RESPONSES,
    operation_id="channelMessagesCreate",
)
async def create_channel_message(
    channel_id: UUID,
    payload: MessageCreate,
    idempotency_key: IdempotencyKey,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
    response: Response,
) -> MessageResponse:
    service = MessageService(session, settings)
    scope = await service.channel_scope(context.user.id, channel_id, interactive=True)
    result = await service.create(context, scope, payload, idempotency_key, request_id)
    response.status_code = status.HTTP_201_CREATED if result.created else status.HTTP_200_OK
    return result.message


@router.get(
    "/messages/{message_id}",
    response_model=MessageResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="messagesGet",
)
async def get_message(
    message_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> MessageResponse:
    return await MessageService(session, settings).get(context.user.id, message_id)


@router.patch(
    "/messages/{message_id}",
    response_model=MessageResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="messagesUpdate",
)
async def update_message(
    message_id: UUID,
    payload: MessageUpdate,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> MessageResponse:
    return await MessageService(session, settings).update(
        context, message_id, payload.content, request_id
    )


@router.delete(
    "/messages/{message_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["messages"],
    responses=ERRORS,
    operation_id="messagesDelete",
)
async def delete_message(
    message_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    await MessageService(session, settings).delete(context, message_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.post(
    "/messages/{message_id}/reactions",
    response_model=ReactionResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["reactions"],
    responses=ERRORS,
    operation_id="reactionsCreate",
)
async def add_reaction(
    message_id: UUID,
    payload: ReactionCreate,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> ReactionResponse:
    return await MessageService(session, settings).add_reaction(
        context, message_id, payload.emoji, request_id
    )


@router.get(
    "/messages/{message_id}/reactions/{emoji}/users",
    response_model=ReactionUsersResponse,
    tags=["reactions"],
    responses=ERRORS,
    operation_id="reactionUsersList",
)
async def list_reaction_users(
    message_id: UUID,
    emoji: str,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: Annotated[int, Query(ge=1, le=50)] = 25,
    cursor: str | None = None,
) -> ReactionUsersResponse:
    return await MessageService(session, settings).reaction_users(
        context.user.id, message_id, emoji, limit, cursor
    )


@router.delete(
    "/messages/{message_id}/reactions/{emoji}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["reactions"],
    responses=ERRORS,
    operation_id="reactionsDelete",
)
async def delete_reaction(
    message_id: UUID,
    emoji: str,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    await MessageService(session, settings).remove_reaction(context, message_id, emoji, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.get(
    "/channels/{channel_id}/read-state",
    response_model=UnreadStateResponse,
    tags=["read-state"],
    responses=ERRORS,
    operation_id="channelReadStateGet",
)
async def get_channel_read_state(
    channel_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> UnreadStateResponse:
    service = MessageService(session, settings)
    scope = await service.channel_scope(context.user.id, channel_id, interactive=False)
    return await service.unread_state(context.user.id, scope)


@router.get(
    "/direct-conversations/{conversation_id}/read-state",
    response_model=UnreadStateResponse,
    tags=["read-state"],
    responses=ERRORS,
    operation_id="directReadStateGet",
)
async def get_direct_read_state(
    conversation_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> UnreadStateResponse:
    service = MessageService(session, settings)
    scope = await service.direct_scope(context.user.id, conversation_id, interactive=False)
    return await service.unread_state(context.user.id, scope)


@router.put(
    "/channels/{channel_id}/read-state",
    response_model=ReadStateResponse,
    tags=["read-state"],
    responses=ERRORS,
    operation_id="channelReadStateUpdate",
)
async def update_channel_read_state(
    channel_id: UUID,
    payload: ReadStateUpdate,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> ReadStateResponse:
    service = MessageService(session, settings)
    scope = await service.channel_scope(context.user.id, channel_id, interactive=False)
    return await service.update_read_state(context, scope, payload.last_read_message_id, request_id)


@router.put(
    "/direct-conversations/{conversation_id}/read-state",
    response_model=ReadStateResponse,
    tags=["read-state"],
    responses=ERRORS,
    operation_id="directReadStateUpdate",
)
async def update_direct_read_state(
    conversation_id: UUID,
    payload: ReadStateUpdate,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> ReadStateResponse:
    service = MessageService(session, settings)
    scope = await service.direct_scope(context.user.id, conversation_id, interactive=False)
    return await service.update_read_state(context, scope, payload.last_read_message_id, request_id)
