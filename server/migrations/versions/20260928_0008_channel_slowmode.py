"""Add authoritative per-channel slowmode and index last channel message per author."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260928_0008"
down_revision: str | None = "20260928_0007"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.add_column(
        "channels",
        sa.Column("slowmode_seconds", sa.Integer(), server_default="0", nullable=False),
    )
    op.create_check_constraint(
        op.f("ck_channels_slowmode_range"), "channels", "slowmode_seconds BETWEEN 0 AND 21600"
    )
    op.create_index(
        "ix_messages_channel_author_created",
        "messages",
        ["channel_id", "author_id", "created_at", "id"],
    )


def downgrade() -> None:
    op.drop_index("ix_messages_channel_author_created", table_name="messages")
    op.drop_constraint(op.f("ck_channels_slowmode_range"), "channels", type_="check")
    op.drop_column("channels", "slowmode_seconds")
