from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import and_, delete, or_, select, update
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    AccountState,
    DirectConversation,
    DirectConversationParticipant,
    FriendRequest,
    FriendRequestState,
    Friendship,
    User,
    UserBlock,
    UserProfile,
)
from orbitchat.moderation.evictions import schedule_direct_media_evictions
from orbitchat.realtime.outbox import enqueue_event, enqueue_events
from orbitchat.relationships.schemas import (
    BlockResponse,
    DirectConversationResponse,
    FriendRequestResponse,
    FriendResponse,
)
from orbitchat.users.schemas import UserResponse


def canonical_friendship(user_a: UUID, user_b: UUID) -> tuple[UUID, UUID]:
    if user_a == user_b:
        raise ApiError(422, "self_relationship", "A user cannot target their own account")
    return (user_a, user_b) if user_a.int < user_b.int else (user_b, user_a)


def direct_conversation_key(user_a: UUID, user_b: UUID) -> str:
    low, high = canonical_friendship(user_a, user_b)
    return f"{low}:{high}"


def _user_response(user: User, profile: UserProfile) -> UserResponse:
    return UserResponse(
        id=user.id,
        username=user.username,
        display_name=user.display_name,
        avatar_storage_id=profile.avatar_storage_id,
        created_at=user.created_at,
    )


class RelationshipService:
    def __init__(self, session: AsyncSession) -> None:
        self.session = session

    async def _lock_pair(self, user_a: UUID, user_b: UUID) -> None:
        ids = sorted((user_a, user_b), key=str)
        rows = list(
            (
                await self.session.scalars(
                    select(User).where(User.id.in_(ids)).order_by(User.id).with_for_update()
                )
            ).all()
        )
        if len(rows) != 2 or any(user.state is not AccountState.ACTIVE for user in rows):
            raise ApiError(404, "user_not_found", "User not found")

    async def _blocked(self, user_a: UUID, user_b: UUID) -> bool:
        return (
            await self.session.scalar(
                select(UserBlock.blocker_id).where(
                    or_(
                        and_(UserBlock.blocker_id == user_a, UserBlock.blocked_id == user_b),
                        and_(UserBlock.blocker_id == user_b, UserBlock.blocked_id == user_a),
                    )
                )
            )
            is not None
        )

    async def _friendship(self, user_a: UUID, user_b: UUID) -> Friendship | None:
        low, high = canonical_friendship(user_a, user_b)
        return await self.session.get(Friendship, (low, high))

    async def _user_summary(self, user_id: UUID) -> UserResponse:
        row = (
            await self.session.execute(
                select(User, UserProfile)
                .join(UserProfile, UserProfile.user_id == User.id)
                .where(User.id == user_id)
            )
        ).one_or_none()
        if row is None:
            raise ApiError(404, "user_not_found", "User not found")
        return _user_response(*row)

    async def _user_summaries(self, user_ids: set[UUID]) -> dict[UUID, UserResponse]:
        if not user_ids:
            return {}
        rows = (
            await self.session.execute(
                select(User, UserProfile)
                .join(UserProfile, UserProfile.user_id == User.id)
                .where(User.id.in_(user_ids))
            )
        ).all()
        summaries = {user.id: _user_response(user, profile) for user, profile in rows}
        if summaries.keys() != user_ids:
            raise ApiError(404, "user_not_found", "User not found")
        return summaries

    async def create_friend_request(
        self, context: AuthContext, recipient_id: UUID, request_id: str
    ) -> FriendRequestResponse:
        sender_id = context.user.id
        low, high = canonical_friendship(sender_id, recipient_id)
        await self._lock_pair(sender_id, recipient_id)
        if await self._blocked(sender_id, recipient_id):
            raise ApiError(409, "relationship_blocked", "This relationship is unavailable")
        if await self._friendship(sender_id, recipient_id) is not None:
            raise ApiError(409, "already_friends", "Users are already friends")
        pending = await self.session.scalar(
            select(FriendRequest).where(
                FriendRequest.pair_low_id == low,
                FriendRequest.pair_high_id == high,
                FriendRequest.state == FriendRequestState.PENDING,
            )
        )
        if pending is not None:
            raise ApiError(409, "friend_request_pending", "A friend request is already pending")
        now = datetime.now(UTC)
        friend_request = FriendRequest(
            sender_id=sender_id,
            recipient_id=recipient_id,
            pair_low_id=low,
            pair_high_id=high,
            state=FriendRequestState.PENDING,
            created_at=now,
            responded_at=None,
        )
        self.session.add(friend_request)
        await self.session.flush()
        await enqueue_event(
            self.session,
            recipient_user_id=recipient_id,
            event_type="friend.requested",
            occurred_at=now,
            data={"request_id": str(friend_request.id), "sender_id": str(sender_id)},
        )
        add_audit_event(
            self.session,
            action="friend.requested",
            request_id=request_id,
            occurred_at=now,
            actor_id=sender_id,
            session_id=context.session.id,
            target_type="friend_request",
            target_id=friend_request.id,
        )
        try:
            await self.session.commit()
        except IntegrityError as exc:
            await self.session.rollback()
            raise ApiError(
                409, "friend_request_pending", "A friend request is already pending"
            ) from exc
        return await self._friend_request_response(friend_request, sender_id)

    async def _friend_request_response(
        self,
        friend_request: FriendRequest,
        requester_id: UUID,
        summaries: dict[UUID, UserResponse] | None = None,
    ) -> FriendRequestResponse:
        return FriendRequestResponse(
            id=friend_request.id,
            sender=(
                summaries[friend_request.sender_id]
                if summaries is not None
                else await self._user_summary(friend_request.sender_id)
            ),
            recipient=(
                summaries[friend_request.recipient_id]
                if summaries is not None
                else await self._user_summary(friend_request.recipient_id)
            ),
            direction="incoming" if friend_request.recipient_id == requester_id else "outgoing",
            state=friend_request.state,
            created_at=friend_request.created_at,
            responded_at=friend_request.responded_at,
        )

    async def list_friend_requests(self, user_id: UUID) -> list[FriendRequestResponse]:
        requests = list(
            (
                await self.session.scalars(
                    select(FriendRequest)
                    .where(
                        or_(
                            FriendRequest.sender_id == user_id,
                            FriendRequest.recipient_id == user_id,
                        ),
                        FriendRequest.state == FriendRequestState.PENDING,
                    )
                    .order_by(FriendRequest.created_at.desc(), FriendRequest.id.desc())
                )
            ).all()
        )
        summaries = await self._user_summaries(
            {user for item in requests for user in (item.sender_id, item.recipient_id)}
        )
        return [await self._friend_request_response(item, user_id, summaries) for item in requests]

    async def respond_to_friend_request(
        self,
        context: AuthContext,
        friend_request_id: UUID,
        *,
        accept: bool,
        request_id: str,
    ) -> FriendRequestResponse:
        friend_request = await self.session.scalar(
            select(FriendRequest).where(FriendRequest.id == friend_request_id).with_for_update()
        )
        if friend_request is None or friend_request.recipient_id != context.user.id:
            raise ApiError(404, "friend_request_not_found", "Friend request not found")
        if friend_request.state is not FriendRequestState.PENDING:
            raise ApiError(409, "friend_request_not_pending", "Friend request is not pending")
        await self._lock_pair(friend_request.sender_id, friend_request.recipient_id)
        now = datetime.now(UTC)
        friend_request.responded_at = now
        event_type = "friend.request.accepted" if accept else "friend.request.rejected"
        if accept:
            if await self._blocked(friend_request.sender_id, friend_request.recipient_id):
                raise ApiError(409, "relationship_blocked", "This relationship is unavailable")
            friend_request.state = FriendRequestState.ACCEPTED
            self.session.add(
                Friendship(
                    user_low_id=friend_request.pair_low_id,
                    user_high_id=friend_request.pair_high_id,
                    created_at=now,
                )
            )
        else:
            friend_request.state = FriendRequestState.REJECTED
        await enqueue_events(
            self.session,
            recipient_user_ids={friend_request.sender_id, friend_request.recipient_id},
            event_type=event_type,
            occurred_at=now,
            data={
                "request_id": str(friend_request.id),
                "sender_id": str(friend_request.sender_id),
                "recipient_id": str(friend_request.recipient_id),
            },
        )
        add_audit_event(
            self.session,
            action=event_type,
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="friend_request",
            target_id=friend_request.id,
        )
        try:
            await self.session.commit()
        except IntegrityError as exc:
            await self.session.rollback()
            raise ApiError(409, "already_friends", "Users are already friends") from exc
        return await self._friend_request_response(friend_request, context.user.id)

    async def list_friends(self, user_id: UUID) -> list[FriendResponse]:
        friendships = list(
            (
                await self.session.scalars(
                    select(Friendship)
                    .where(
                        or_(
                            Friendship.user_low_id == user_id,
                            Friendship.user_high_id == user_id,
                        )
                    )
                    .order_by(Friendship.created_at.desc())
                )
            ).all()
        )
        summaries = await self._user_summaries(
            {
                item.user_high_id if item.user_low_id == user_id else item.user_low_id
                for item in friendships
            }
        )
        items: list[FriendResponse] = []
        for friendship in friendships:
            friend_id = (
                friendship.user_high_id
                if friendship.user_low_id == user_id
                else friendship.user_low_id
            )
            items.append(
                FriendResponse(user=summaries[friend_id], created_at=friendship.created_at)
            )
        return items

    async def remove_friend(self, context: AuthContext, friend_id: UUID, request_id: str) -> None:
        low, high = canonical_friendship(context.user.id, friend_id)
        await self._lock_pair(context.user.id, friend_id)
        friendship = await self.session.get(Friendship, (low, high))
        if friendship is None:
            raise ApiError(404, "friendship_not_found", "Friendship not found")
        await self.session.delete(friendship)
        now = datetime.now(UTC)
        await enqueue_events(
            self.session,
            recipient_user_ids={context.user.id, friend_id},
            event_type="friend.removed",
            occurred_at=now,
            data={"user_id": str(context.user.id), "friend_id": str(friend_id)},
        )
        add_audit_event(
            self.session,
            action="friend.removed",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="user",
            target_id=friend_id,
        )
        await self.session.commit()

    async def list_blocks(self, user_id: UUID) -> list[BlockResponse]:
        blocks = list(
            (
                await self.session.scalars(
                    select(UserBlock)
                    .where(UserBlock.blocker_id == user_id)
                    .order_by(UserBlock.created_at.desc())
                )
            ).all()
        )
        summaries = await self._user_summaries({block.blocked_id for block in blocks})
        return [
            BlockResponse(user=summaries[block.blocked_id], created_at=block.created_at)
            for block in blocks
        ]

    async def block_user(self, context: AuthContext, blocked_id: UUID, request_id: str) -> None:
        low, high = canonical_friendship(context.user.id, blocked_id)
        await self._lock_pair(context.user.id, blocked_id)
        now = datetime.now(UTC)
        conversations = select(DirectConversationParticipant.conversation_id).where(
            DirectConversationParticipant.user_id == context.user.id,
            DirectConversationParticipant.conversation_id.in_(
                select(DirectConversationParticipant.conversation_id).where(
                    DirectConversationParticipant.user_id == blocked_id
                )
            ),
        )
        for conversation_id in await self.session.scalars(conversations):
            await schedule_direct_media_evictions(
                self.session, conversation_id=conversation_id, now=now
            )
        await self.session.execute(
            insert(UserBlock)
            .values(blocker_id=context.user.id, blocked_id=blocked_id, created_at=now)
            .on_conflict_do_nothing(index_elements=[UserBlock.blocker_id, UserBlock.blocked_id])
        )
        await self.session.execute(
            delete(Friendship).where(Friendship.user_low_id == low, Friendship.user_high_id == high)
        )
        await self.session.execute(
            update(FriendRequest)
            .where(
                FriendRequest.pair_low_id == low,
                FriendRequest.pair_high_id == high,
                FriendRequest.state == FriendRequestState.PENDING,
            )
            .values(state=FriendRequestState.CANCELLED, responded_at=now)
        )
        await enqueue_event(
            self.session,
            recipient_user_id=context.user.id,
            event_type="user.blocked",
            occurred_at=now,
            data={"user_id": str(blocked_id)},
        )
        add_audit_event(
            self.session,
            action="user.blocked",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="user",
            target_id=blocked_id,
        )
        await self.session.commit()

    async def unblock_user(self, context: AuthContext, blocked_id: UUID, request_id: str) -> None:
        result = await self.session.execute(
            delete(UserBlock).where(
                UserBlock.blocker_id == context.user.id, UserBlock.blocked_id == blocked_id
            )
        )
        if result.rowcount == 0:  # type: ignore[attr-defined]
            raise ApiError(404, "block_not_found", "Block not found")
        now = datetime.now(UTC)
        add_audit_event(
            self.session,
            action="user.unblocked",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="user",
            target_id=blocked_id,
        )
        await self.session.commit()

    async def create_direct_conversation(
        self, context: AuthContext, participant_id: UUID, request_id: str
    ) -> DirectConversationResponse:
        await self._lock_pair(context.user.id, participant_id)
        if await self._blocked(context.user.id, participant_id):
            raise ApiError(409, "relationship_blocked", "This relationship is unavailable")
        if await self._friendship(context.user.id, participant_id) is None:
            raise ApiError(403, "friendship_required", "Direct conversations require friendship")
        key = direct_conversation_key(context.user.id, participant_id)
        now = datetime.now(UTC)
        conversation_id = uuid7()
        inserted_id = await self.session.scalar(
            insert(DirectConversation)
            .values(
                id=conversation_id,
                direct_key=key,
                created_at=now,
                last_activity_at=now,
            )
            .on_conflict_do_nothing(index_elements=[DirectConversation.direct_key])
            .returning(DirectConversation.id)
        )
        if inserted_id is None:
            conversation = await self.session.scalar(
                select(DirectConversation).where(DirectConversation.direct_key == key)
            )
            if conversation is None:  # pragma: no cover - protected by unique key
                raise RuntimeError("direct conversation upsert failed")
            return await self._direct_response(conversation)
        conversation = await self.session.get(DirectConversation, inserted_id)
        if conversation is None:  # pragma: no cover - returned by insert
            raise RuntimeError("direct conversation insert failed")
        self.session.add_all(
            [
                DirectConversationParticipant(
                    conversation_id=inserted_id, user_id=user_id, joined_at=now
                )
                for user_id in (context.user.id, participant_id)
            ]
        )
        await enqueue_events(
            self.session,
            recipient_user_ids={context.user.id, participant_id},
            event_type="conversation.created",
            occurred_at=now,
            data={"conversation_id": str(inserted_id)},
        )
        add_audit_event(
            self.session,
            action="conversation.created",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="direct_conversation",
            target_id=inserted_id,
        )
        await self.session.commit()
        return await self._direct_response(conversation)

    async def _direct_response(
        self, conversation: DirectConversation
    ) -> DirectConversationResponse:
        participant_ids = list(
            (
                await self.session.scalars(
                    select(DirectConversationParticipant.user_id)
                    .where(DirectConversationParticipant.conversation_id == conversation.id)
                    .order_by(DirectConversationParticipant.user_id)
                )
            ).all()
        )
        return DirectConversationResponse(
            id=conversation.id,
            participants=[await self._user_summary(user_id) for user_id in participant_ids],
            created_at=conversation.created_at,
            last_activity_at=conversation.last_activity_at,
        )

    async def list_direct_conversations(self, user_id: UUID) -> list[DirectConversationResponse]:
        conversations = list(
            (
                await self.session.scalars(
                    select(DirectConversation)
                    .join(
                        DirectConversationParticipant,
                        DirectConversationParticipant.conversation_id == DirectConversation.id,
                    )
                    .where(DirectConversationParticipant.user_id == user_id)
                    .order_by(
                        DirectConversation.last_activity_at.desc(), DirectConversation.id.desc()
                    )
                )
            ).all()
        )
        participants: dict[UUID, list[UUID]] = {item.id: [] for item in conversations}
        if participants:
            for conversation_id, participant in (
                await self.session.execute(
                    select(
                        DirectConversationParticipant.conversation_id,
                        DirectConversationParticipant.user_id,
                    )
                    .where(DirectConversationParticipant.conversation_id.in_(participants))
                    .order_by(DirectConversationParticipant.user_id)
                )
            ).all():
                participants[conversation_id].append(participant)
        summaries = await self._user_summaries(
            {user for ids in participants.values() for user in ids}
        )
        return [
            DirectConversationResponse(
                id=item.id,
                participants=[summaries[user] for user in participants[item.id]],
                created_at=item.created_at,
                last_activity_at=item.last_activity_at,
            )
            for item in conversations
        ]

    async def get_direct_conversation(
        self, user_id: UUID, conversation_id: UUID
    ) -> DirectConversationResponse:
        conversation = await self.session.scalar(
            select(DirectConversation)
            .join(
                DirectConversationParticipant,
                DirectConversationParticipant.conversation_id == DirectConversation.id,
            )
            .where(
                DirectConversation.id == conversation_id,
                DirectConversationParticipant.user_id == user_id,
            )
        )
        if conversation is None:
            raise ApiError(404, "conversation_not_found", "Conversation not found")
        return await self._direct_response(conversation)
