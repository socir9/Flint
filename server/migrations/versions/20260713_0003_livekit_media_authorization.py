"""add LiveKit media grants and webhook state

Revision ID: 20260713_0003
Revises: 20260713_0002
Created: 2026-07-13 14:00:00.000000
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260713_0003"
down_revision: str | None = "20260713_0002"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "media_room_grants",
        sa.Column("user_id", sa.Uuid(), nullable=False),
        sa.Column("session_id", sa.Uuid(), nullable=False),
        sa.Column(
            "resource_type",
            sa.Enum(
                "voice_channel",
                "direct_call",
                name="media_resource_type",
                native_enum=False,
                create_constraint=True,
            ),
            nullable=False,
        ),
        sa.Column("resource_id", sa.Uuid(), nullable=False),
        sa.Column("room_name", sa.String(length=96), nullable=False),
        sa.Column("participant_identity", sa.String(length=80), nullable=False),
        sa.Column("publish_sources", sa.JSON(), nullable=False),
        sa.Column("issued_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("expires_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("id", sa.Uuid(), nullable=False),
        sa.CheckConstraint(
            "expires_at > issued_at", name=op.f("ck_media_room_grants_expiry_after_issue")
        ),
        sa.ForeignKeyConstraint(
            ["session_id"],
            ["device_sessions.id"],
            name=op.f("fk_media_room_grants_session_id_device_sessions"),
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["user_id"],
            ["users.id"],
            name=op.f("fk_media_room_grants_user_id_users"),
            ondelete="CASCADE",
        ),
        sa.PrimaryKeyConstraint("id", name=op.f("pk_media_room_grants")),
    )
    op.create_index(
        "ix_media_room_grants_identity_room_expiry",
        "media_room_grants",
        ["participant_identity", "room_name", "expires_at"],
        unique=False,
    )
    op.create_index(
        "ix_media_room_grants_resource",
        "media_room_grants",
        ["resource_type", "resource_id", "issued_at"],
        unique=False,
    )
    op.create_table(
        "media_webhook_events",
        sa.Column("id", sa.String(length=64), nullable=False),
        sa.Column("event_type", sa.String(length=64), nullable=False),
        sa.Column("room_name", sa.String(length=96), nullable=True),
        sa.Column("participant_identity", sa.String(length=80), nullable=True),
        sa.Column("event_created_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("received_at", sa.DateTime(timezone=True), nullable=False),
        sa.PrimaryKeyConstraint("id", name=op.f("pk_media_webhook_events")),
    )
    op.create_index(
        "ix_media_webhook_events_received",
        "media_webhook_events",
        ["received_at"],
        unique=False,
    )
    op.create_table(
        "media_participants",
        sa.Column("room_name", sa.String(length=96), nullable=False),
        sa.Column("participant_identity", sa.String(length=80), nullable=False),
        sa.Column("user_id", sa.Uuid(), nullable=False),
        sa.Column("session_id", sa.Uuid(), nullable=True),
        sa.Column(
            "resource_type",
            sa.Enum(
                "voice_channel",
                "direct_call",
                name="media_resource_type",
                native_enum=False,
                create_constraint=True,
            ),
            nullable=False,
        ),
        sa.Column("resource_id", sa.Uuid(), nullable=False),
        sa.Column(
            "state",
            sa.Enum(
                "joined",
                "left",
                "aborted",
                name="media_participant_state",
                native_enum=False,
                create_constraint=True,
            ),
            nullable=False,
        ),
        sa.Column("joined_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("left_at", sa.DateTime(timezone=True), nullable=True),
        sa.Column("last_event_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("last_event_id", sa.String(length=64), nullable=False),
        sa.Column("id", sa.Uuid(), nullable=False),
        sa.ForeignKeyConstraint(
            ["last_event_id"],
            ["media_webhook_events.id"],
            name=op.f("fk_media_participants_last_event_id_media_webhook_events"),
            ondelete="RESTRICT",
        ),
        sa.ForeignKeyConstraint(
            ["session_id"],
            ["device_sessions.id"],
            name=op.f("fk_media_participants_session_id_device_sessions"),
            ondelete="SET NULL",
        ),
        sa.ForeignKeyConstraint(
            ["user_id"],
            ["users.id"],
            name=op.f("fk_media_participants_user_id_users"),
            ondelete="CASCADE",
        ),
        sa.PrimaryKeyConstraint("id", name=op.f("pk_media_participants")),
        sa.UniqueConstraint(
            "room_name",
            "participant_identity",
            name="uq_media_participants_room_identity",
        ),
    )
    op.create_index(
        "ix_media_participants_resource_state",
        "media_participants",
        ["resource_type", "resource_id", "state"],
        unique=False,
    )
    op.create_index(
        "ix_media_participants_user_state",
        "media_participants",
        ["user_id", "state"],
        unique=False,
    )


def downgrade() -> None:
    op.drop_index("ix_media_participants_user_state", table_name="media_participants")
    op.drop_index("ix_media_participants_resource_state", table_name="media_participants")
    op.drop_table("media_participants")
    op.drop_index("ix_media_webhook_events_received", table_name="media_webhook_events")
    op.drop_table("media_webhook_events")
    op.drop_index("ix_media_room_grants_resource", table_name="media_room_grants")
    op.drop_index("ix_media_room_grants_identity_room_expiry", table_name="media_room_grants")
    op.drop_table("media_room_grants")
