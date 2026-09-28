"""Persist server bans, member timeouts and durable voice evictions for moderation."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260928_0007"
down_revision: str | None = "20260926_0006"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.add_column(
        "server_members", sa.Column("timeout_until", sa.DateTime(timezone=True), nullable=True)
    )
    op.create_table(
        "server_bans",
        sa.Column("server_id", sa.Uuid(), nullable=False),
        sa.Column("user_id", sa.Uuid(), nullable=False),
        sa.Column("moderator_id", sa.Uuid(), nullable=True),
        sa.Column("reason", sa.String(length=512), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("revoked_at", sa.DateTime(timezone=True), nullable=True),
        sa.Column("revoked_by_id", sa.Uuid(), nullable=True),
        sa.Column("id", sa.Uuid(), nullable=False),
        sa.CheckConstraint(
            "reason IS NULL OR char_length(reason) BETWEEN 1 AND 512",
            name=op.f("ck_server_bans_reason_length"),
        ),
        sa.CheckConstraint(
            "revoked_at IS NULL OR revoked_at >= created_at",
            name=op.f("ck_server_bans_revocation_after_creation"),
        ),
        sa.ForeignKeyConstraint(
            ["server_id"],
            ["community_servers.id"],
            name=op.f("fk_server_bans_server_id_community_servers"),
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["user_id"],
            ["users.id"],
            name=op.f("fk_server_bans_user_id_users"),
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["moderator_id"],
            ["users.id"],
            name=op.f("fk_server_bans_moderator_id_users"),
            ondelete="SET NULL",
        ),
        sa.ForeignKeyConstraint(
            ["revoked_by_id"],
            ["users.id"],
            name=op.f("fk_server_bans_revoked_by_id_users"),
            ondelete="SET NULL",
        ),
        sa.PrimaryKeyConstraint("id", name=op.f("pk_server_bans")),
    )
    op.create_index(
        "uq_server_bans_active_user",
        "server_bans",
        ["server_id", "user_id"],
        unique=True,
        postgresql_where=sa.text("revoked_at IS NULL"),
    )
    op.create_index(
        "ix_server_bans_server_created", "server_bans", ["server_id", "created_at"], unique=False
    )
    op.create_table(
        "media_evictions",
        sa.Column("user_id", sa.Uuid(), nullable=False),
        sa.Column("room_name", sa.String(length=96), nullable=False),
        sa.Column("participant_identity", sa.String(length=80), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("next_attempt_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("completed_at", sa.DateTime(timezone=True), nullable=True),
        sa.Column("attempts", sa.SmallInteger(), nullable=False),
        sa.Column("id", sa.Uuid(), nullable=False),
        sa.CheckConstraint("attempts >= 0", name=op.f("ck_media_evictions_nonnegative_attempts")),
        sa.ForeignKeyConstraint(
            ["user_id"],
            ["users.id"],
            name=op.f("fk_media_evictions_user_id_users"),
            ondelete="CASCADE",
        ),
        sa.PrimaryKeyConstraint("id", name=op.f("pk_media_evictions")),
    )
    op.create_index(
        "uq_media_evictions_pending_target",
        "media_evictions",
        ["room_name", "participant_identity"],
        unique=True,
        postgresql_where=sa.text("completed_at IS NULL"),
    )
    op.create_index(
        "ix_media_evictions_due",
        "media_evictions",
        ["completed_at", "next_attempt_at"],
        unique=False,
    )
    # Memberships banned before this revision become explicit, attributable-to-nobody bans.
    op.execute(
        "INSERT INTO server_bans (id, server_id, user_id, created_at) "
        "SELECT id, server_id, user_id, now() FROM server_members WHERE state = 'banned'"
    )


def downgrade() -> None:
    op.drop_index("ix_media_evictions_due", table_name="media_evictions")
    op.drop_index("uq_media_evictions_pending_target", table_name="media_evictions")
    op.drop_table("media_evictions")
    op.drop_index("ix_server_bans_server_created", table_name="server_bans")
    op.drop_index("uq_server_bans_active_user", table_name="server_bans")
    op.drop_table("server_bans")
    op.drop_column("server_members", "timeout_until")
