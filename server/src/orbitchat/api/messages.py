from __future__ import annotations

from datetime import UTC, datetime
from typing import Annotated, Any
from uuid import UUID

from fastapi import APIRouter, Header, Query, Response, status
from pydantic import BaseModel
from sqlalchemy import select

from orbitchat.api.dependencies import (
    AuthDependency,
    RequestIdDependency,
    SessionDependency,
    SettingsDependency,
)
from orbitchat.core.errors import ApiError, ErrorEnvelope
from orbitchat.db.models import DirectConversationParticipant, Message, ReadState
from orbitchat.messages.pins import MessagePinService
from orbitchat.messages.schemas import (
    MessageCreate,
    MessagePinResponse,
    MessageResponse,
    MessageSearchResponse,
    MessagesResponse,
    MessageUpdate,
    PinnedMessagesResponse,
    ReactionCreate,
    ReactionResponse,
    ReactionUsersResponse,
    ReadStateResponse,
    ReadStateUpdate,
    UnreadStateResponse,
)
from orbitchat.messages.search import MessageSearchService, SearchFilters
from orbitchat.messages.service import MessageService
from orbitchat.moderation.schemas import ModeratorMessageDeleteRequest
from orbitchat.realtime.outbox import enqueue_events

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
MUTATION_RESPONSES: dict[int | str, dict[str, Any]] = {
    **ERRORS,
    429: {
        "model": ErrorEnvelope,
        "description": "Account message budget exceeded. Retry-After is in seconds.",
        "headers": {"Retry-After": {"schema": {"type": "integer", "minimum": 1}}},
    },
    503: {"model": ErrorEnvelope, "description": "Account message budget unavailable"},
}
CREATE_RESPONSES: dict[int | str, dict[str, Any]] = {
    **MUTATION_RESPONSES,
    200: {"model": MessageResponse, "description": "Exact idempotent replay"},
}
CHANNEL_CREATE_RESPONSES: dict[int | str, dict[str, Any]] = {
    **CREATE_RESPONSES,
    429: {
        **MUTATION_RESPONSES[429],
        "description": "Account message budget or channel slowmode. Retry-After is in seconds.",
    },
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
    scope = await service.channel_scope(
        context.user.id, channel_id, interactive=False, include_recipients=False
    )
    return await service.list(scope, limit=limit, cursor=cursor)


@router.post(
    "/channels/{channel_id}/messages",
    response_model=MessageResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["messages"],
    responses=CHANNEL_CREATE_RESPONSES,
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
    "/messages/search",
    response_model=MessageSearchResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="messagesSearch",
    description=(
        "Search non-deleted messages in every channel and direct conversation the caller can "
        "currently view. Filters combine with AND. `after` is inclusive and `before` exclusive; "
        "both must carry an explicit UTC offset. `has_attachments` restricts results to messages "
        "with one or more attachments. Results are newest first."
    ),
)
async def search_messages(
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    q: Annotated[str | None, Query(max_length=200, description="Case-insensitive text")] = None,
    author_id: UUID | None = None,
    channel_id: UUID | None = None,
    conversation_id: UUID | None = None,
    has_attachments: bool = Query(
        default=False, description="Only messages containing one or more attachments"
    ),
    after: datetime | None = None,
    before: datetime | None = None,
    limit: Annotated[int, Query(ge=1, le=50)] = 25,
    cursor: str | None = None,
) -> MessageSearchResponse:
    query = q.strip() if q else None
    if query is not None and len(query) < 2:
        if query:
            raise ApiError(422, "search_query_too_short", "Search text must have two characters")
        query = None
    for value in (after, before):
        if value is not None and value.utcoffset() is None:
            raise ApiError(
                422, "search_time_zone_required", "Date filters must include a time zone offset"
            )
    filters = SearchFilters(
        query=query,
        author_id=author_id,
        channel_id=channel_id,
        conversation_id=conversation_id,
        has_attachments=has_attachments,
        after=after.astimezone(UTC) if after else None,
        before=before.astimezone(UTC) if before else None,
    )
    return await MessageSearchService(session, settings).search(
        context.user.id, filters, limit=limit, cursor=cursor
    )


@router.get(
    "/channels/{channel_id}/pins",
    response_model=PinnedMessagesResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="channelMessagePinsList",
)
async def list_channel_pins(
    channel_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: Annotated[int, Query(ge=1, le=100)] = 50,
    cursor: str | None = None,
) -> PinnedMessagesResponse:
    return await MessagePinService(session, settings).list_channel(
        context.user.id, channel_id, limit=limit, cursor=cursor
    )


@router.get(
    "/direct-conversations/{conversation_id}/pins",
    response_model=PinnedMessagesResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="directMessagePinsList",
)
async def list_direct_pins(
    conversation_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: Annotated[int, Query(ge=1, le=100)] = 50,
    cursor: str | None = None,
) -> PinnedMessagesResponse:
    return await MessagePinService(session, settings).list_conversation(
        context.user.id, conversation_id, limit=limit, cursor=cursor
    )


@router.put(
    "/messages/{message_id}/pin",
    response_model=MessagePinResponse,
    tags=["messages"],
    responses=ERRORS,
    operation_id="messagesPin",
    description=(
        "Pin a message. Channel pins require MANAGE_MESSAGES; direct-conversation participants "
        "may pin unless interaction is blocked. Pin changes are delivered through realtime."
    ),
)
async def pin_message(
    message_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> MessagePinResponse:
    return await MessagePinService(session, settings).pin(context.user.id, message_id)


@router.delete(
    "/messages/{message_id}/pin",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["messages"],
    responses=ERRORS,
    operation_id="messagesUnpin",
)
async def unpin_message(
    message_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> Response:
    await MessagePinService(session, settings).unpin(context.user.id, message_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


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
    responses=MUTATION_RESPONSES,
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
    responses=MUTATION_RESPONSES,
    operation_id="messagesDelete",
    description=(
        "In a one-to-one direct conversation either participant can delete a message and "
        "all its attachments for both participants. Channel messages require authorship "
        "or channel moderation permissions and role hierarchy."
    ),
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
    "/messages/{message_id}/moderator-delete",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["moderation"],
    responses=ERRORS,
    operation_id="moderationMessageDelete",
    description=(
        "Delete another member's channel message. Requires channel `MANAGE_MESSAGES` and a "
        "strictly higher role than an active author; the audit entry never stores content."
    ),
)
async def moderator_delete_message(
    message_id: UUID,
    payload: ModeratorMessageDeleteRequest,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    await MessageService(session, settings).delete(
        context, message_id, request_id, moderator_request=True, reason=payload.reason
    )
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.post(
    "/messages/{message_id}/reactions",
    response_model=ReactionResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["reactions"],
    responses=MUTATION_RESPONSES,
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
    responses=MUTATION_RESPONSES,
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
    scope = await service.channel_scope(
        context.user.id, channel_id, interactive=False, include_recipients=False
    )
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
    scope = await service.channel_scope(
        context.user.id, channel_id, interactive=False, include_recipients=False
    )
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


class DeliveryAck(BaseModel):
    message_id: UUID


class Position(DeliveryAck):
    created_at: datetime


class ReadPosition(Position):
    read_at: datetime


class Receipts(BaseModel):
    user_id: UUID
    delivered: Position | None
    read: ReadPosition | None


@router.put(
    "/direct-conversations/{conversation_id}/delivery",
    status_code=204,
    responses=ERRORS,
    operation_id="directDelivery",
)
async def deliver_direct(
    conversation_id: UUID,
    payload: DeliveryAck,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> None:
    uid = context.user.id
    scope = await MessageService(session, settings).direct_scope(
        uid, conversation_id, interactive=True
    )
    target = await session.get(Message, payload.message_id)
    if (
        target is None
        or target.direct_conversation_id != conversation_id
        or target.author_id not in scope.recipients - {uid}
        or target.deleted_at is not None
    ):
        raise ApiError(422, "invalid_delivery", "Expected an incoming direct message")
    row = await session.get(
        DirectConversationParticipant, (conversation_id, uid), with_for_update=True
    )
    if row is None:
        raise ApiError(404, "conversation_not_found", "Conversation not found")
    if (
        row.delivered_id
        and row.delivered_created_at
        and (row.delivered_created_at, row.delivered_id) >= (target.created_at, target.id)
    ):
        return
    row.delivered_id, row.delivered_created_at = target.id, target.created_at
    await enqueue_events(
        session,
        recipient_user_ids=set(scope.recipients),
        event_type="conversation.updated",
        occurred_at=datetime.now(UTC),
        data={
            "scope": scope.key,
            "conversation_id": str(conversation_id),
            "user_id": str(uid),
            "last_delivered_message_id": str(target.id),
            "created_at": target.created_at.isoformat(),
        },
    )
    await session.commit()


@router.get(
    "/direct-conversations/{conversation_id}/receipts",
    responses=ERRORS,
    operation_id="directReceipts",
)
async def direct_receipts(
    conversation_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
) -> Receipts:
    uid = context.user.id
    scope = await MessageService(session, settings).direct_scope(
        uid, conversation_id, interactive=True
    )
    (peer,) = scope.recipients - {uid}
    row = await session.get(DirectConversationParticipant, (conversation_id, peer))
    read = (
        await session.execute(
            select(Message.id, Message.created_at, ReadState.last_read_at)
            .join(ReadState, ReadState.last_read_message_id == Message.id)
            .where(
                ReadState.user_id == peer,
                ReadState.scope_key == scope.key,
                Message.direct_conversation_id == conversation_id,
            )
        )
    ).one_or_none()
    return Receipts(
        user_id=peer,
        delivered=Position(message_id=row.delivered_id, created_at=row.delivered_created_at)
        if row and row.delivered_id and row.delivered_created_at
        else None,
        read=ReadPosition(message_id=read.id, created_at=read.created_at, read_at=read.last_read_at)
        if read
        else None,
    )
