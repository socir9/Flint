from __future__ import annotations

from typing import Any
from uuid import UUID

from fastapi import APIRouter, Response, status

from orbitchat.api.dependencies import AuthDependency, RequestIdDependency, SessionDependency
from orbitchat.core.errors import ErrorEnvelope
from orbitchat.relationships.schemas import (
    BlocksResponse,
    DirectConversationCreate,
    DirectConversationResponse,
    DirectConversationsResponse,
    FriendRequestCreate,
    FriendRequestResponse,
    FriendRequestsResponse,
    FriendsResponse,
)
from orbitchat.relationships.service import RelationshipService

router = APIRouter()
ERRORS: dict[int | str, dict[str, Any]] = {
    401: {"model": ErrorEnvelope, "description": "Authentication required"},
    403: {"model": ErrorEnvelope, "description": "Relationship authorization denied"},
    404: {"model": ErrorEnvelope, "description": "Resource not found"},
    409: {"model": ErrorEnvelope, "description": "Relationship state conflict"},
    422: {"model": ErrorEnvelope, "description": "Input validation failed"},
}


@router.get(
    "/friends",
    response_model=FriendsResponse,
    tags=["friends"],
    responses=ERRORS,
    operation_id="friendsList",
)
async def list_friends(context: AuthDependency, session: SessionDependency) -> FriendsResponse:
    return FriendsResponse(items=await RelationshipService(session).list_friends(context.user.id))


@router.get(
    "/friends/requests",
    response_model=FriendRequestsResponse,
    tags=["friends"],
    responses=ERRORS,
    operation_id="friendRequestsList",
)
async def list_friend_requests(
    context: AuthDependency, session: SessionDependency
) -> FriendRequestsResponse:
    return FriendRequestsResponse(
        items=await RelationshipService(session).list_friend_requests(context.user.id)
    )


@router.post(
    "/friends/requests",
    response_model=FriendRequestResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["friends"],
    responses=ERRORS,
    operation_id="friendRequestsCreate",
)
async def create_friend_request(
    payload: FriendRequestCreate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> FriendRequestResponse:
    return await RelationshipService(session).create_friend_request(
        context, payload.recipient_id, request_id
    )


@router.post(
    "/friends/requests/{friend_request_id}/accept",
    response_model=FriendRequestResponse,
    tags=["friends"],
    responses=ERRORS,
    operation_id="friendRequestsAccept",
)
async def accept_friend_request(
    friend_request_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> FriendRequestResponse:
    return await RelationshipService(session).respond_to_friend_request(
        context, friend_request_id, accept=True, request_id=request_id
    )


@router.post(
    "/friends/requests/{friend_request_id}/reject",
    response_model=FriendRequestResponse,
    tags=["friends"],
    responses=ERRORS,
    operation_id="friendRequestsReject",
)
async def reject_friend_request(
    friend_request_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> FriendRequestResponse:
    return await RelationshipService(session).respond_to_friend_request(
        context, friend_request_id, accept=False, request_id=request_id
    )


@router.delete(
    "/friends/{friend_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["friends"],
    responses=ERRORS,
    operation_id="friendsRemove",
)
async def remove_friend(
    friend_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await RelationshipService(session).remove_friend(context, friend_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.get(
    "/blocks",
    response_model=BlocksResponse,
    tags=["blocks"],
    responses=ERRORS,
    operation_id="blocksList",
)
async def list_blocks(context: AuthDependency, session: SessionDependency) -> BlocksResponse:
    return BlocksResponse(items=await RelationshipService(session).list_blocks(context.user.id))


@router.post(
    "/blocks/{user_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["blocks"],
    responses=ERRORS,
    operation_id="blocksCreate",
)
async def create_block(
    user_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await RelationshipService(session).block_user(context, user_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.delete(
    "/blocks/{user_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["blocks"],
    responses=ERRORS,
    operation_id="blocksDelete",
)
async def delete_block(
    user_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await RelationshipService(session).unblock_user(context, user_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.post(
    "/direct-conversations",
    response_model=DirectConversationResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["direct-conversations"],
    responses=ERRORS,
    operation_id="directConversationsCreate",
)
async def create_direct_conversation(
    payload: DirectConversationCreate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> DirectConversationResponse:
    return await RelationshipService(session).create_direct_conversation(
        context, payload.participant_id, request_id
    )


@router.get(
    "/direct-conversations",
    response_model=DirectConversationsResponse,
    tags=["direct-conversations"],
    responses=ERRORS,
    operation_id="directConversationsList",
)
async def list_direct_conversations(
    context: AuthDependency, session: SessionDependency
) -> DirectConversationsResponse:
    return DirectConversationsResponse(
        items=await RelationshipService(session).list_direct_conversations(context.user.id)
    )


@router.get(
    "/direct-conversations/{conversation_id}",
    response_model=DirectConversationResponse,
    tags=["direct-conversations"],
    responses=ERRORS,
    operation_id="directConversationsGet",
)
async def get_direct_conversation(
    conversation_id: UUID, context: AuthDependency, session: SessionDependency
) -> DirectConversationResponse:
    return await RelationshipService(session).get_direct_conversation(
        context.user.id, conversation_id
    )
