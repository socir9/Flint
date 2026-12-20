from __future__ import annotations

from datetime import datetime
from enum import Enum, IntFlag, StrEnum
from typing import Any
from uuid import UUID

from sqlalchemy import (
    JSON,
    BigInteger,
    Boolean,
    CheckConstraint,
    DateTime,
    ForeignKey,
    Index,
    Integer,
    LargeBinary,
    SmallInteger,
    String,
    UniqueConstraint,
    Uuid,
    text,
)
from sqlalchemy import (
    Enum as SAEnum,
)
from sqlalchemy.orm import Mapped, mapped_column

from orbitchat.db.base import Base, TimestampMixin, UUIDPrimaryKeyMixin


def _enum_values(members: type[Enum]) -> list[str]:
    return [str(member.value) for member in members]


def enum_type(enum: type[Enum], name: str) -> SAEnum:  # type: ignore[type-arg]
    return SAEnum(
        enum,
        name=name,
        native_enum=False,
        create_constraint=True,
        validate_strings=True,
        values_callable=_enum_values,
    )


class AccountState(StrEnum):
    ACTIVE = "active"
    DISABLED = "disabled"
    PENDING_DELETION = "pending_deletion"


class PresencePreference(StrEnum):
    EVERYONE = "everyone"
    FRIENDS = "friends"
    HIDDEN = "hidden"


class FriendRequestState(StrEnum):
    PENDING = "pending"
    ACCEPTED = "accepted"
    REJECTED = "rejected"
    CANCELLED = "cancelled"


class MembershipState(StrEnum):
    ACTIVE = "active"
    LEFT = "left"
    BANNED = "banned"


class ChannelType(StrEnum):
    TEXT = "text"
    VOICE = "voice"
    CATEGORY = "category"


class OverrideTargetType(StrEnum):
    ROLE = "role"
    MEMBER = "member"


class UploadState(StrEnum):
    PENDING = "pending"
    QUARANTINED = "quarantined"
    READY = "ready"
    REJECTED = "rejected"
    EXPIRED = "expired"
    DELETED = "deleted"


class UploadPurpose(StrEnum):
    ATTACHMENT = "attachment"
    VOICE_MESSAGE = "voice_message"
    AVATAR = "avatar"
    SERVER_ICON = "server_icon"


class MediaResourceType(StrEnum):
    VOICE_CHANNEL = "voice_channel"
    DIRECT_CALL = "direct_call"


class MediaParticipantState(StrEnum):
    JOINED = "joined"
    LEFT = "left"
    ABORTED = "aborted"


class Permission(IntFlag):
    VIEW_CHANNEL = 1 << 0
    SEND_MESSAGES = 1 << 1
    MANAGE_MESSAGES = 1 << 2
    MANAGE_CHANNELS = 1 << 3
    MANAGE_SERVER = 1 << 4
    MANAGE_ROLES = 1 << 5
    CREATE_INVITES = 1 << 6
    CONNECT = 1 << 7
    SPEAK = 1 << 8
    STREAM = 1 << 9
    KICK_MEMBERS = 1 << 10
    BAN_MEMBERS = 1 << 11
    MODERATE_MEMBERS = 1 << 12
    VIEW_AUDIT_LOG = 1 << 13
    ADMINISTRATOR = 1 << 30


DEFAULT_MEMBER_PERMISSIONS = int(
    Permission.VIEW_CHANNEL
    | Permission.SEND_MESSAGES
    | Permission.CREATE_INVITES
    | Permission.CONNECT
    | Permission.SPEAK
    | Permission.STREAM
)
ALL_PERMISSIONS = int(
    Permission.VIEW_CHANNEL
    | Permission.SEND_MESSAGES
    | Permission.MANAGE_MESSAGES
    | Permission.MANAGE_CHANNELS
    | Permission.MANAGE_SERVER
    | Permission.MANAGE_ROLES
    | Permission.CREATE_INVITES
    | Permission.CONNECT
    | Permission.SPEAK
    | Permission.STREAM
    | Permission.KICK_MEMBERS
    | Permission.BAN_MEMBERS
    | Permission.MODERATE_MEMBERS
    | Permission.VIEW_AUDIT_LOG
    | Permission.ADMINISTRATOR
)
# A timed-out member keeps read access only; every interactive or moderation bit is removed.
TIMEOUT_ALLOWED_PERMISSIONS = int(Permission.VIEW_CHANNEL)


class User(UUIDPrimaryKeyMixin, TimestampMixin, Base):
    __tablename__ = "users"

    username: Mapped[str] = mapped_column(String(32), nullable=False)
    normalized_username: Mapped[str] = mapped_column(String(32), nullable=False, unique=True)
    display_name: Mapped[str] = mapped_column(String(64), nullable=False)
    password_hash: Mapped[str] = mapped_column(String(512), nullable=False)
    state: Mapped[AccountState] = mapped_column(
        enum_type(AccountState, "account_state"), nullable=False, default=AccountState.ACTIVE
    )
    password_changed_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))

    __table_args__ = (
        CheckConstraint("char_length(username) BETWEEN 3 AND 32", name="username_length"),
        CheckConstraint(
            "char_length(normalized_username) BETWEEN 3 AND 32", name="normalized_username_length"
        ),
        CheckConstraint("char_length(display_name) BETWEEN 1 AND 64", name="display_name_length"),
        Index("ix_users_normalized_username_prefix", "normalized_username"),
    )


class MessageBudgetWindow(Base):
    __tablename__ = "message_budget_windows"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    reset_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    consumed: Mapped[int] = mapped_column(Integer, nullable=False)

    __table_args__ = (CheckConstraint("consumed > 0", name="positive_consumed"),)


class UserProfile(TimestampMixin, Base):
    __tablename__ = "user_profiles"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    bio: Mapped[str | None] = mapped_column(String(500))
    avatar_storage_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("storage_objects.id", ondelete="SET NULL")
    )
    banner_storage_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("storage_objects.id", ondelete="SET NULL")
    )
    accent_color: Mapped[str | None] = mapped_column(String(7))
    pill_style: Mapped[int | None] = mapped_column(Integer)
    pill_secondary_color: Mapped[str | None] = mapped_column(String(7))
    presence_preference: Mapped[PresencePreference] = mapped_column(
        enum_type(PresencePreference, "presence_preference"),
        nullable=False,
        default=PresencePreference.EVERYONE,
    )
    status_text: Mapped[str | None] = mapped_column(String(128))

    __table_args__ = (
        CheckConstraint(
            "accent_color IS NULL OR accent_color ~ '^#[0-9A-Fa-f]{6}$'", name="accent_color_hex"
        ),
        CheckConstraint(
            "pill_style IS NULL OR pill_style BETWEEN 0 AND 2", name="pill_style_range"
        ),
        CheckConstraint(
            "pill_secondary_color IS NULL OR pill_secondary_color ~ '^#[0-9A-Fa-f]{6}$'",
            name="pill_secondary_color_hex",
        ),
    )


class DeviceSession(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "device_sessions"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    token_family_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False, unique=True)
    device_name: Mapped[str] = mapped_column(String(100), nullable=False)
    user_agent: Mapped[str | None] = mapped_column(String(512))
    ip_hash: Mapped[bytes | None] = mapped_column(LargeBinary(32))
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    last_used_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    expires_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    revoked_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    suspicious_reuse: Mapped[bool] = mapped_column(Boolean, nullable=False, default=False)

    __table_args__ = (
        CheckConstraint("expires_at > created_at", name="session_expiry_after_creation"),
        Index("ix_device_sessions_user_active", "user_id", "revoked_at"),
    )


class RefreshToken(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "refresh_tokens"

    session_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("device_sessions.id", ondelete="CASCADE"), nullable=False
    )
    parent_token_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("refresh_tokens.id", ondelete="SET NULL")
    )
    token_hash: Mapped[bytes] = mapped_column(LargeBinary(32), nullable=False, unique=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    expires_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    used_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    revoked_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))

    __table_args__ = (
        CheckConstraint("expires_at > created_at", name="refresh_expiry_after_creation"),
        Index("ix_refresh_tokens_session_active", "session_id", "revoked_at"),
    )


class FriendRequest(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "friend_requests"

    sender_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    recipient_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    pair_low_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    pair_high_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    state: Mapped[FriendRequestState] = mapped_column(
        enum_type(FriendRequestState, "friend_request_state"),
        nullable=False,
        default=FriendRequestState.PENDING,
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    responded_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))

    __table_args__ = (
        CheckConstraint("sender_id <> recipient_id", name="different_users"),
        CheckConstraint("pair_low_id < pair_high_id", name="canonical_pair"),
        Index(
            "uq_friend_requests_pending_pair",
            "pair_low_id",
            "pair_high_id",
            unique=True,
            postgresql_where=text("state = 'pending'"),
        ),
        Index("ix_friend_requests_recipient_state", "recipient_id", "state", "created_at"),
    )


class Friendship(Base):
    __tablename__ = "friendships"

    user_low_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    user_high_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (
        CheckConstraint("user_low_id < user_high_id", name="canonical_order"),
        Index("ix_friendships_high_user", "user_high_id"),
    )


class UserBlock(Base):
    __tablename__ = "user_blocks"

    blocker_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    blocked_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (
        CheckConstraint("blocker_id <> blocked_id", name="different_users"),
        Index("ix_user_blocks_blocked", "blocked_id"),
    )


class DirectConversation(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "direct_conversations"

    direct_key: Mapped[str] = mapped_column(String(73), nullable=False, unique=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    last_activity_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)


class DirectCall(Base):
    __tablename__ = "direct_calls"

    conversation_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True),
        ForeignKey("direct_conversations.id", ondelete="CASCADE"),
        primary_key=True,
    )
    call_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    caller_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    state: Mapped[str] = mapped_column(String(16), nullable=False)
    expires_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    __table_args__ = (
        CheckConstraint(
            "state IN ('ringing','accepted','declined','ended','expired')", name="valid_state"
        ),
    )


class DirectConversationParticipant(Base):
    delivered_id: Mapped[UUID | None] = mapped_column(Uuid(as_uuid=True))
    delivered_created_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    __tablename__ = "direct_conversation_participants"

    conversation_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True),
        ForeignKey("direct_conversations.id", ondelete="CASCADE"),
        primary_key=True,
    )
    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    joined_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (Index("ix_direct_participants_user", "user_id", "conversation_id"),)


class CommunityServer(UUIDPrimaryKeyMixin, TimestampMixin, Base):
    __tablename__ = "community_servers"

    owner_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="RESTRICT"), nullable=False
    )
    name: Mapped[str] = mapped_column(String(100), nullable=False)
    description: Mapped[str | None] = mapped_column(String(1000))
    icon_storage_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("storage_objects.id", ondelete="SET NULL")
    )

    __table_args__ = (
        CheckConstraint("char_length(name) BETWEEN 1 AND 100", name="name_length"),
        Index("ix_community_servers_owner", "owner_id"),
    )


class ServerMember(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "server_members"

    server_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("community_servers.id", ondelete="CASCADE"), nullable=False
    )
    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    nickname: Mapped[str | None] = mapped_column(String(64))
    joined_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    state: Mapped[MembershipState] = mapped_column(
        enum_type(MembershipState, "membership_state"),
        nullable=False,
        default=MembershipState.ACTIVE,
    )
    timeout_until: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))

    __table_args__ = (
        UniqueConstraint("server_id", "user_id", name="uq_server_members_server_user"),
        Index("ix_server_members_user_state", "user_id", "state"),
    )


class ServerBan(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "server_bans"

    server_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("community_servers.id", ondelete="CASCADE"), nullable=False
    )
    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    moderator_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="SET NULL")
    )
    reason: Mapped[str | None] = mapped_column(String(512))
    target_role_position: Mapped[int | None] = mapped_column(Integer)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    revoked_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    revoked_by_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="SET NULL")
    )

    __table_args__ = (
        CheckConstraint(
            "reason IS NULL OR char_length(reason) BETWEEN 1 AND 512", name="reason_length"
        ),
        CheckConstraint(
            "target_role_position IS NULL OR target_role_position >= 0",
            name="nonnegative_target_role_position",
        ),
        CheckConstraint(
            "revoked_at IS NULL OR revoked_at >= created_at", name="revocation_after_creation"
        ),
        Index(
            "uq_server_bans_active_user",
            "server_id",
            "user_id",
            unique=True,
            postgresql_where=text("revoked_at IS NULL"),
        ),
        Index("ix_server_bans_server_created", "server_id", "created_at"),
        Index(
            "ix_server_bans_active_cursor",
            "server_id",
            "created_at",
            "id",
            postgresql_where=text("revoked_at IS NULL"),
        ),
    )


class ServerRole(UUIDPrimaryKeyMixin, TimestampMixin, Base):
    __tablename__ = "server_roles"

    server_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("community_servers.id", ondelete="CASCADE"), nullable=False
    )
    name: Mapped[str] = mapped_column(String(64), nullable=False)
    position: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    permissions: Mapped[int] = mapped_column(BigInteger, nullable=False, default=0)
    managed: Mapped[bool] = mapped_column(Boolean, nullable=False, default=False)

    __table_args__ = (
        UniqueConstraint("server_id", "position", name="uq_server_roles_server_position"),
        CheckConstraint("position >= 0", name="nonnegative_position"),
        CheckConstraint("permissions >= 0", name="nonnegative_permissions"),
        Index("ix_server_roles_server", "server_id", "position"),
    )


class ServerMemberRole(Base):
    __tablename__ = "server_member_roles"

    member_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("server_members.id", ondelete="CASCADE"), primary_key=True
    )
    role_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("server_roles.id", ondelete="CASCADE"), primary_key=True
    )
    assigned_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (Index("ix_server_member_roles_role", "role_id"),)


class Channel(UUIDPrimaryKeyMixin, TimestampMixin, Base):
    __tablename__ = "channels"

    server_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("community_servers.id", ondelete="CASCADE"), nullable=False
    )
    category_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("channels.id", ondelete="SET NULL")
    )
    type: Mapped[ChannelType] = mapped_column(
        enum_type(ChannelType, "channel_type"), nullable=False
    )
    name: Mapped[str] = mapped_column(String(100), nullable=False)
    topic: Mapped[str | None] = mapped_column(String(1024))
    position: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    is_private: Mapped[bool] = mapped_column(Boolean, nullable=False, default=False)
    media_settings: Mapped[dict[str, Any]] = mapped_column(JSON, nullable=False, default=dict)
    slowmode_seconds: Mapped[int] = mapped_column(Integer, nullable=False, server_default="0")

    __table_args__ = (
        UniqueConstraint("server_id", "position", name="uq_channels_server_position"),
        CheckConstraint("position >= 0", name="nonnegative_position"),
        CheckConstraint("char_length(name) BETWEEN 1 AND 100", name="name_length"),
        CheckConstraint("slowmode_seconds BETWEEN 0 AND 21600", name="slowmode_range"),
        Index("ix_channels_server_type", "server_id", "type", "position"),
    )


class ChannelPermissionOverride(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "channel_permission_overrides"

    channel_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("channels.id", ondelete="CASCADE"), nullable=False
    )
    target_type: Mapped[OverrideTargetType] = mapped_column(
        enum_type(OverrideTargetType, "override_target_type"), nullable=False
    )
    target_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    allow_permissions: Mapped[int] = mapped_column(BigInteger, nullable=False, default=0)
    deny_permissions: Mapped[int] = mapped_column(BigInteger, nullable=False, default=0)

    __table_args__ = (
        UniqueConstraint(
            "channel_id", "target_type", "target_id", name="uq_channel_overrides_target"
        ),
        CheckConstraint("allow_permissions >= 0", name="nonnegative_allow"),
        CheckConstraint("deny_permissions >= 0", name="nonnegative_deny"),
        CheckConstraint("(allow_permissions & deny_permissions) = 0", name="allow_deny_disjoint"),
    )


class Invite(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "invites"

    code: Mapped[str] = mapped_column(String(32), nullable=False, unique=True)
    server_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("community_servers.id", ondelete="CASCADE"), nullable=False
    )
    channel_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("channels.id", ondelete="SET NULL")
    )
    creator_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    expires_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    max_uses: Mapped[int | None] = mapped_column(Integer)
    uses: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    revoked_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))

    __table_args__ = (
        CheckConstraint("max_uses IS NULL OR max_uses > 0", name="positive_max_uses"),
        CheckConstraint("uses >= 0", name="nonnegative_uses"),
        CheckConstraint("max_uses IS NULL OR uses <= max_uses", name="uses_within_limit"),
        CheckConstraint(
            "expires_at IS NULL OR expires_at > created_at", name="expiry_after_creation"
        ),
        Index("ix_invites_server_active", "server_id", "revoked_at"),
    )


class Message(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "messages"

    author_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="SET NULL")
    )
    direct_conversation_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("direct_conversations.id", ondelete="CASCADE")
    )
    channel_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("channels.id", ondelete="CASCADE")
    )
    scope_key: Mapped[str] = mapped_column(String(38), nullable=False)
    content: Mapped[str | None] = mapped_column(String(4000))
    reactions_revision: Mapped[int] = mapped_column(Integer, nullable=False, server_default="0")
    reply_to_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("messages.id", ondelete="SET NULL"), index=True
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    edited_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    deleted_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    idempotency_key: Mapped[str] = mapped_column(String(128), nullable=False)
    client_nonce: Mapped[str | None] = mapped_column(String(128))

    __table_args__ = (
        CheckConstraint(
            "(direct_conversation_id IS NULL) <> (channel_id IS NULL)", name="exactly_one_target"
        ),
        CheckConstraint(
            "content IS NULL OR char_length(content) BETWEEN 1 AND 4000", name="content_length"
        ),
        UniqueConstraint(
            "author_id", "scope_key", "idempotency_key", name="uq_messages_author_scope_idempotency"
        ),
        Index("ix_messages_channel_cursor", "channel_id", "created_at", "id"),
        Index("ix_messages_channel_author_created", "channel_id", "author_id", "created_at", "id"),
        Index("ix_messages_direct_cursor", "direct_conversation_id", "created_at", "id"),
        Index("ix_messages_scope_created", "scope_key", "created_at", "id"),
        Index("ix_messages_author_created", "author_id", "created_at", "id"),
        Index(
            "ix_messages_content_trgm",
            "content",
            postgresql_using="gin",
            postgresql_ops={"content": "gin_trgm_ops"},
            postgresql_where=text("deleted_at IS NULL"),
        ),
    )


class MessagePin(Base):
    __tablename__ = "message_pins"

    message_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("messages.id", ondelete="CASCADE"), primary_key=True
    )
    pinned_by_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="SET NULL")
    )
    pinned_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (Index("ix_message_pins_pinned_at", "pinned_at", "message_id"),)


class MessageReaction(Base):
    __tablename__ = "message_reactions"

    message_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("messages.id", ondelete="CASCADE"), primary_key=True
    )
    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    emoji: Mapped[str] = mapped_column(String(64), primary_key=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (
        CheckConstraint("char_length(emoji) BETWEEN 1 AND 64", name="emoji_length"),
        Index("ix_message_reactions_message", "message_id"),
        Index("ix_message_reactions_users", "message_id", "emoji", "user_id"),
    )


class StorageObject(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "storage_objects"

    owner_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    server_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True),
        ForeignKey(
            "community_servers.id",
            ondelete="SET NULL",
            use_alter=True,
            name="fk_storage_objects_server_id_community_servers",
        ),
    )
    scope_key: Mapped[str | None] = mapped_column(String(38))
    bucket: Mapped[str] = mapped_column(String(63), nullable=False)
    object_key: Mapped[str] = mapped_column(String(512), nullable=False, unique=True)
    display_filename: Mapped[str] = mapped_column(String(255), nullable=False)
    claimed_content_type: Mapped[str] = mapped_column(String(127), nullable=False)
    detected_content_type: Mapped[str | None] = mapped_column(String(127))
    expected_size: Mapped[int] = mapped_column(BigInteger, nullable=False)
    actual_size: Mapped[int | None] = mapped_column(BigInteger)
    expected_checksum_sha256: Mapped[str] = mapped_column(String(64), nullable=False)
    actual_checksum_sha256: Mapped[str | None] = mapped_column(String(64))
    state: Mapped[UploadState] = mapped_column(
        enum_type(UploadState, "upload_state"), nullable=False, default=UploadState.PENDING
    )
    purpose: Mapped[UploadPurpose] = mapped_column(
        enum_type(UploadPurpose, "upload_purpose"), nullable=False
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    expires_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    completed_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    deleted_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    scan_result: Mapped[str | None] = mapped_column(String(64))
    image_width: Mapped[int | None] = mapped_column(Integer)
    image_height: Mapped[int | None] = mapped_column(Integer)
    audio_duration_ms: Mapped[int | None] = mapped_column(Integer)
    audio_codec: Mapped[str | None] = mapped_column(String(32))
    waveform: Mapped[list[int] | None] = mapped_column(JSON(none_as_null=True))

    __table_args__ = (
        CheckConstraint("expected_size >= 0", name="nonnegative_expected_size"),
        CheckConstraint("actual_size IS NULL OR actual_size >= 0", name="nonnegative_actual_size"),
        CheckConstraint("expires_at > created_at", name="expiry_after_creation"),
        CheckConstraint(
            "(image_width IS NULL AND image_height IS NULL) OR "
            "(image_width > 0 AND image_height > 0)",
            name="complete_image_dimensions",
        ),
        CheckConstraint(
            "audio_duration_ms IS NULL OR audio_duration_ms > 0",
            name="positive_audio_duration",
        ),
        CheckConstraint(
            "waveform IS NULL OR CASE WHEN json_typeof(waveform) = 'array' "
            "THEN json_array_length(waveform) <= 256 ELSE false END",
            name="storage_waveform_limit",
        ),
        Index("ix_storage_objects_owner_state", "owner_id", "state", "created_at"),
        Index("ix_storage_objects_server_state", "server_id", "state", "created_at"),
        Index("ix_storage_objects_expiry", "state", "expires_at"),
    )


class UploadResourceLease(Base):
    __tablename__ = "upload_resource_leases"

    token: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), primary_key=True)
    reserved_bytes: Mapped[int] = mapped_column(BigInteger, nullable=False)
    expires_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    __table_args__ = (
        CheckConstraint("reserved_bytes >= 0", name="reserved_bytes"),
        Index("ix_upload_resource_leases_expiry", "expires_at"),
    )


class MultipartTransfer(Base):
    """Durable protocol-v2 upload and verification lease; legacy states stay unchanged."""

    __tablename__ = "multipart_transfers"

    upload_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("storage_objects.id", ondelete="CASCADE"), primary_key=True
    )
    owner_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    client_nonce: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    storage_upload_id: Mapped[str] = mapped_column(String(512), nullable=False)
    part_size: Mapped[int] = mapped_column(BigInteger, nullable=False)
    state: Mapped[str] = mapped_column(String(16), nullable=False)
    verified_bytes: Mapped[int] = mapped_column(BigInteger, nullable=False, default=0)
    error_code: Mapped[str | None] = mapped_column(String(64))
    lease_token: Mapped[UUID | None] = mapped_column(Uuid(as_uuid=True))
    lease_until: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    retry_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    attempts: Mapped[int] = mapped_column(Integer, nullable=False, default=0)
    finalized_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    completion_pending: Mapped[bool] = mapped_column(
        Boolean, nullable=False, default=False, server_default=text("false")
    )
    cleanup_failures: Mapped[int] = mapped_column(
        SmallInteger, nullable=False, default=0, server_default=text("0")
    )

    __table_args__ = (
        UniqueConstraint("owner_id", "client_nonce", name="uq_multipart_owner_nonce"),
        CheckConstraint("part_size >= 5242880 AND part_size <= 5368709120", name="part_size"),
        CheckConstraint("verified_bytes >= 0", name="verified_bytes"),
        CheckConstraint(
            "state IN ('uploading','verifying','ready','failed','cancelled')", name="state"
        ),
        Index("ix_multipart_jobs", "state", "retry_at", "lease_until"),
    )


class MessageAttachment(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "message_attachments"

    message_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("messages.id", ondelete="CASCADE"), nullable=False
    )
    storage_object_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("storage_objects.id", ondelete="RESTRICT"), unique=True
    )
    file_name: Mapped[str] = mapped_column(String(255), nullable=False)
    content_type: Mapped[str] = mapped_column(String(127), nullable=False)
    size: Mapped[int] = mapped_column(BigInteger, nullable=False)
    checksum_sha256: Mapped[str] = mapped_column(String(64), nullable=False)
    position: Mapped[int] = mapped_column(Integer, nullable=False)
    image_width: Mapped[int | None] = mapped_column(Integer)
    image_height: Mapped[int | None] = mapped_column(Integer)

    __table_args__ = (
        CheckConstraint("size >= 0", name="nonnegative_size"),
        CheckConstraint("position >= 0", name="nonnegative_position"),
        UniqueConstraint("message_id", "position", name="uq_message_attachments_message_position"),
        CheckConstraint(
            "(image_width IS NULL AND image_height IS NULL) OR "
            "(image_width > 0 AND image_height > 0)",
            name="complete_image_dimensions",
        ),
        Index("ix_message_attachments_message", "message_id"),
    )


class VoiceMessageMetadata(Base):
    __tablename__ = "voice_message_metadata"

    attachment_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True),
        ForeignKey("message_attachments.id", ondelete="CASCADE"),
        primary_key=True,
    )
    duration_ms: Mapped[int] = mapped_column(Integer, nullable=False)
    codec: Mapped[str] = mapped_column(String(32), nullable=False)
    mime_type: Mapped[str] = mapped_column(String(127), nullable=False)
    waveform: Mapped[list[int] | None] = mapped_column(JSON(none_as_null=True))

    __table_args__ = (
        CheckConstraint("duration_ms > 0", name="positive_duration"),
        CheckConstraint(
            "waveform IS NULL OR CASE WHEN json_typeof(waveform) = 'array' "
            "THEN json_array_length(waveform) <= 256 ELSE false END",
            name="waveform_limit",
        ),
    )


class ReadState(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "read_states"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    direct_conversation_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("direct_conversations.id", ondelete="CASCADE")
    )
    channel_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("channels.id", ondelete="CASCADE")
    )
    scope_key: Mapped[str] = mapped_column(String(38), nullable=False)
    last_read_message_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("messages.id", ondelete="SET NULL")
    )
    last_read_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (
        CheckConstraint(
            "(direct_conversation_id IS NULL) <> (channel_id IS NULL)", name="exactly_one_target"
        ),
        UniqueConstraint("user_id", "scope_key", name="uq_read_states_user_scope"),
    )


class MediaRoomGrant(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "media_room_grants"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    session_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("device_sessions.id", ondelete="CASCADE"), nullable=False
    )
    resource_type: Mapped[MediaResourceType] = mapped_column(
        enum_type(MediaResourceType, "media_resource_type"), nullable=False
    )
    resource_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    room_name: Mapped[str] = mapped_column(String(96), nullable=False)
    participant_identity: Mapped[str] = mapped_column(String(80), nullable=False)
    publish_sources: Mapped[list[str]] = mapped_column(JSON, nullable=False, default=list)
    issued_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    expires_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (
        CheckConstraint("expires_at > issued_at", name="expiry_after_issue"),
        Index(
            "ix_media_room_grants_identity_room_expiry",
            "participant_identity",
            "room_name",
            "expires_at",
        ),
        Index("ix_media_room_grants_resource", "resource_type", "resource_id", "issued_at"),
    )


class MediaWebhookEvent(Base):
    __tablename__ = "media_webhook_events"

    id: Mapped[str] = mapped_column(String(64), primary_key=True)
    event_type: Mapped[str] = mapped_column(String(64), nullable=False)
    room_name: Mapped[str | None] = mapped_column(String(96))
    participant_identity: Mapped[str | None] = mapped_column(String(80))
    event_created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    received_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)

    __table_args__ = (Index("ix_media_webhook_events_received", "received_at"),)


class MediaParticipant(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "media_participants"

    room_name: Mapped[str] = mapped_column(String(96), nullable=False)
    participant_identity: Mapped[str] = mapped_column(String(80), nullable=False)
    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    session_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("device_sessions.id", ondelete="SET NULL")
    )
    resource_type: Mapped[MediaResourceType] = mapped_column(
        enum_type(MediaResourceType, "media_resource_type"), nullable=False
    )
    resource_id: Mapped[UUID] = mapped_column(Uuid(as_uuid=True), nullable=False)
    state: Mapped[MediaParticipantState] = mapped_column(
        enum_type(MediaParticipantState, "media_participant_state"), nullable=False
    )
    joined_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    left_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    last_event_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    last_event_id: Mapped[str] = mapped_column(
        String(64), ForeignKey("media_webhook_events.id", ondelete="RESTRICT"), nullable=False
    )

    __table_args__ = (
        UniqueConstraint(
            "room_name", "participant_identity", name="uq_media_participants_room_identity"
        ),
        Index("ix_media_participants_resource_state", "resource_type", "resource_id", "state"),
        Index("ix_media_participants_user_state", "user_id", "state"),
    )


class MediaEviction(UUIDPrimaryKeyMixin, Base):
    """Durable request to disconnect a voice participant who lost access."""

    __tablename__ = "media_evictions"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    room_name: Mapped[str] = mapped_column(String(96), nullable=False)
    participant_identity: Mapped[str] = mapped_column(String(80), nullable=False)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    next_attempt_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    completed_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    attempts: Mapped[int] = mapped_column(SmallInteger, nullable=False, default=0)

    __table_args__ = (
        CheckConstraint("attempts >= 0", name="nonnegative_attempts"),
        Index(
            "uq_media_evictions_pending_target",
            "room_name",
            "participant_identity",
            unique=True,
            postgresql_where=text("completed_at IS NULL"),
        ),
        Index("ix_media_evictions_due", "completed_at", "next_attempt_at"),
    )


class AuditLog(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "audit_logs"

    server_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("community_servers.id", ondelete="SET NULL")
    )
    actor_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="SET NULL")
    )
    session_id: Mapped[UUID | None] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("device_sessions.id", ondelete="SET NULL")
    )
    action: Mapped[str] = mapped_column(String(100), nullable=False)
    target_type: Mapped[str | None] = mapped_column(String(50))
    target_id: Mapped[UUID | None] = mapped_column(Uuid(as_uuid=True))
    occurred_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    request_id: Mapped[str] = mapped_column(String(64), nullable=False)
    metadata_safe: Mapped[dict[str, Any]] = mapped_column(JSON, nullable=False, default=dict)

    __table_args__ = (
        Index("ix_audit_logs_server_time", "server_id", "occurred_at", "id"),
        Index("ix_audit_logs_server_action_time", "server_id", "action", "occurred_at", "id"),
        Index("ix_audit_logs_server_actor_time", "server_id", "actor_id", "occurred_at", "id"),
        Index(
            "ix_audit_logs_server_target_time",
            "server_id",
            "target_type",
            "target_id",
            "occurred_at",
            "id",
        ),
        Index("ix_audit_logs_actor_time", "actor_id", "occurred_at"),
        Index("ix_audit_logs_target", "target_type", "target_id", "occurred_at"),
    )


class EventSequence(Base):
    __tablename__ = "event_sequences"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), primary_key=True
    )
    last_sequence: Mapped[int] = mapped_column(BigInteger, nullable=False, default=0)

    __table_args__ = (CheckConstraint("last_sequence >= 0", name="nonnegative_sequence"),)


class PushSubscription(UUIDPrimaryKeyMixin, TimestampMixin, Base):
    __tablename__ = "push_subscriptions"

    user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    token: Mapped[str] = mapped_column(String(4096), nullable=False, unique=True)
    platform: Mapped[str] = mapped_column(String(32), nullable=False, default="android")

    __table_args__ = (
        Index("ix_push_subscriptions_user", "user_id"),
        CheckConstraint("char_length(token) BETWEEN 20 AND 4096", name="push_token_length"),
    )


class OutboxEvent(UUIDPrimaryKeyMixin, Base):
    __tablename__ = "outbox_events"

    recipient_user_id: Mapped[UUID] = mapped_column(
        Uuid(as_uuid=True), ForeignKey("users.id", ondelete="CASCADE"), nullable=False
    )
    sequence: Mapped[int] = mapped_column(BigInteger, nullable=False)
    event_type: Mapped[str] = mapped_column(String(100), nullable=False)
    occurred_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), nullable=False)
    data: Mapped[dict[str, Any]] = mapped_column(JSON, nullable=False)
    published_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True))
    publish_attempts: Mapped[int] = mapped_column(SmallInteger, nullable=False, default=0)

    __table_args__ = (
        UniqueConstraint(
            "recipient_user_id", "sequence", name="uq_outbox_events_recipient_sequence"
        ),
        CheckConstraint("sequence > 0", name="positive_sequence"),
        CheckConstraint("publish_attempts >= 0", name="nonnegative_publish_attempts"),
        Index("ix_outbox_events_pending", "published_at", "occurred_at"),
        Index("ix_outbox_events_replay", "recipient_user_id", "sequence"),
        Index(
            "ix_outbox_events_pending_recipient_sequence",
            "recipient_user_id",
            "sequence",
            postgresql_where=text("published_at IS NULL"),
        ),
    )
