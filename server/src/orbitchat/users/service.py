from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import and_, exists, or_, select, union
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import (
    AccountState,
    DirectConversationParticipant,
    Friendship,
    MembershipState,
    ServerMember,
    StorageObject,
    UploadPurpose,
    UploadState,
    User,
    UserBlock,
    UserProfile,
)
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.users.schemas import (
    PublicUserProfileResponse,
    UpdateMeRequest,
    UserProfileResponse,
    UserResponse,
)


@dataclass(frozen=True, slots=True)
class SearchResult:
    items: list[UserResponse]
    next_cursor: str | None


def _profile_response(user: User, profile: UserProfile) -> UserProfileResponse:
    return UserProfileResponse(
        id=user.id,
        username=user.username,
        display_name=user.display_name,
        avatar_storage_id=profile.avatar_storage_id,
        created_at=user.created_at,
        bio=profile.bio,
        banner_storage_id=profile.banner_storage_id,
        accent_color=profile.accent_color,
        presence_preference=profile.presence_preference,
        status_text=profile.status_text,
        pill_style=profile.pill_style,
        pill_secondary_color=profile.pill_secondary_color,
    )


def _user_response(user: User, profile: UserProfile) -> UserResponse:
    return UserResponse(
        id=user.id,
        username=user.username,
        display_name=user.display_name,
        avatar_storage_id=profile.avatar_storage_id,
        created_at=user.created_at,
    )


class UserService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def get_me(self, context: AuthContext) -> UserProfileResponse:
        profile = await self.session.get(UserProfile, context.user.id)
        if profile is None:
            raise ApiError(500, "profile_missing", "User profile is unavailable")
        return _profile_response(context.user, profile)

    async def update_me(
        self, context: AuthContext, update_request: UpdateMeRequest, request_id: str
    ) -> UserProfileResponse:
        user = await self.session.scalar(
            select(User).where(User.id == context.user.id).with_for_update()
        )
        profile = await self.session.scalar(
            select(UserProfile).where(UserProfile.user_id == context.user.id).with_for_update()
        )
        if user is None or profile is None:
            raise ApiError(500, "profile_missing", "User profile is unavailable")
        if "avatar_upload_id" in update_request.model_fields_set:
            avatar_id = update_request.avatar_upload_id
            if avatar_id is not None:
                avatar = await self.session.scalar(
                    select(StorageObject).where(StorageObject.id == avatar_id).with_for_update()
                )
                if (
                    avatar is None
                    or avatar.owner_id != user.id
                    or avatar.purpose is not UploadPurpose.AVATAR
                    or avatar.state is not UploadState.READY
                ):
                    raise ApiError(422, "avatar_invalid", "Choose a completed avatar upload")
            profile.avatar_storage_id = avatar_id
        if "banner_upload_id" in update_request.model_fields_set:
            banner_id = update_request.banner_upload_id
            if banner_id is not None:
                banner = await self.session.scalar(
                    select(StorageObject).where(StorageObject.id == banner_id).with_for_update()
                )
                if (
                    banner is None
                    or banner.owner_id != user.id
                    or banner.purpose is not UploadPurpose.AVATAR
                    or banner.state is not UploadState.READY
                ):
                    raise ApiError(422, "banner_invalid", "Choose a completed profile image upload")
            profile.banner_storage_id = banner_id
        now = datetime.now(UTC)
        changes = update_request.model_fields_set
        if "display_name" in changes:
            if update_request.display_name is None:
                raise ApiError(422, "validation_failed", "Display name cannot be empty")
            user.display_name = update_request.display_name
        if "bio" in changes:
            profile.bio = update_request.bio
        if "accent_color" in changes:
            profile.accent_color = update_request.accent_color
        if "pill_style" in changes:
            profile.pill_style = update_request.pill_style
        if "pill_secondary_color" in changes:
            profile.pill_secondary_color = update_request.pill_secondary_color
        if "presence_preference" in changes and update_request.presence_preference is not None:
            profile.presence_preference = update_request.presence_preference
        if "status_text" in changes:
            profile.status_text = update_request.status_text
        user.updated_at = now
        profile.updated_at = now
        add_audit_event(
            self.session,
            action="user.profile_updated",
            request_id=request_id,
            occurred_at=now,
            actor_id=user.id,
            session_id=context.session.id,
            target_type="user",
            target_id=user.id,
            metadata_safe={"fields": sorted(changes)},
        )
        await enqueue_events(
            self.session,
            recipient_user_ids=await self._profile_recipients(user.id),
            event_type="user.profile_updated",
            occurred_at=now,
            data={"user": _user_response(user, profile).model_dump(mode="json")},
        )
        await self.session.commit()
        return _profile_response(user, profile)

    async def _profile_recipients(self, user_id: UUID) -> set[UUID]:
        """Notify existing relationships; never disclose profile changes across blocks."""
        servers = select(ServerMember.server_id).where(
            ServerMember.user_id == user_id, ServerMember.state == MembershipState.ACTIVE
        )
        conversations = select(DirectConversationParticipant.conversation_id).where(
            DirectConversationParticipant.user_id == user_id
        )
        candidates = union(
            select(Friendship.user_high_id).where(Friendship.user_low_id == user_id),
            select(Friendship.user_low_id).where(Friendship.user_high_id == user_id),
            select(ServerMember.user_id).where(
                ServerMember.server_id.in_(servers), ServerMember.state == MembershipState.ACTIVE
            ),
            select(DirectConversationParticipant.user_id).where(
                DirectConversationParticipant.conversation_id.in_(conversations)
            ),
        ).subquery()
        blocked = exists().where(
            or_(
                and_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == User.id),
                and_(UserBlock.blocked_id == user_id, UserBlock.blocker_id == User.id),
            )
        )
        recipients = set(
            await self.session.scalars(
                select(User.id).where(
                    User.id.in_(select(candidates)), User.state == AccountState.ACTIVE, ~blocked
                )
            )
        )
        recipients.add(user_id)
        return recipients

    async def get_public_profile(
        self, requester_id: UUID, user_id: UUID
    ) -> PublicUserProfileResponse:
        # Keep the same active-account and bidirectional block boundary as usersGet.
        await self.get_user(requester_id, user_id)
        user = await self.session.get(User, user_id)
        profile = await self.session.get(UserProfile, user_id)
        if user is None or profile is None:
            raise ApiError(404, "user_not_found", "User not found")
        public = _profile_response(user, profile).model_dump(exclude={"presence_preference"})
        if profile.pill_style != 2:
            public["banner_storage_id"] = None
        return PublicUserProfileResponse.model_validate(public)

    async def get_user(self, requester_id: UUID, user_id: UUID) -> UserResponse:
        blocked = exists().where(
            or_(
                and_(UserBlock.blocker_id == requester_id, UserBlock.blocked_id == user_id),
                and_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == requester_id),
            )
        )
        row = (
            await self.session.execute(
                select(User, UserProfile)
                .join(UserProfile, UserProfile.user_id == User.id)
                .where(User.id == user_id, User.state == AccountState.ACTIVE, ~blocked)
            )
        ).one_or_none()
        if row is None:
            raise ApiError(404, "user_not_found", "User not found")
        user, profile = row
        return _user_response(user, profile)

    async def search_users(
        self,
        requester_id: UUID,
        query: str,
        *,
        limit: int,
        cursor: str | None,
    ) -> SearchResult:
        normalized = query.strip().casefold()
        if len(normalized) < 2:
            raise ApiError(422, "search_query_too_short", "Search query must have two characters")
        after_username = ""
        after_id = "00000000-0000-0000-0000-000000000000"
        if cursor:
            payload = decode_cursor(cursor, self.settings)
            try:
                after_username = payload["username"]
                after_id = payload["id"]
                UUID(after_id)
            except (KeyError, ValueError) as exc:
                raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc

        blocked = exists().where(
            or_(
                and_(UserBlock.blocker_id == requester_id, UserBlock.blocked_id == User.id),
                and_(UserBlock.blocker_id == User.id, UserBlock.blocked_id == requester_id),
            )
        )
        statement = (
            select(User, UserProfile)
            .join(UserProfile, UserProfile.user_id == User.id)
            .where(
                User.id != requester_id,
                User.state == AccountState.ACTIVE,
                User.normalized_username.startswith(normalized, autoescape=True),
                ~blocked,
                or_(
                    User.normalized_username > after_username,
                    and_(
                        User.normalized_username == after_username,
                        User.id > UUID(after_id),
                    ),
                ),
            )
            .order_by(User.normalized_username, User.id)
            .limit(limit + 1)
        )
        rows = list((await self.session.execute(statement)).all())
        has_more = len(rows) > limit
        selected = rows[:limit]
        items = [_user_response(user, profile) for user, profile in selected]
        next_cursor = None
        if has_more and selected:
            last_user = selected[-1][0]
            next_cursor = encode_cursor(
                {"username": last_user.normalized_username, "id": str(last_user.id)}, self.settings
            )
        return SearchResult(items=items, next_cursor=next_cursor)
