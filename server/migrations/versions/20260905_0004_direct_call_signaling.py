"""Persist direct call invitations and atomic state transitions."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260905_0004"
down_revision: str | None = "20260713_0003"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "direct_calls",
        sa.Column(
            "conversation_id",
            sa.Uuid(),
            sa.ForeignKey("direct_conversations.id", ondelete="CASCADE"),
            primary_key=True,
        ),
        sa.Column("call_id", sa.Uuid(), nullable=False),
        sa.Column(
            "caller_id", sa.Uuid(), sa.ForeignKey("users.id", ondelete="CASCADE"), nullable=False
        ),
        sa.Column("state", sa.String(16), nullable=False),
        sa.Column("expires_at", sa.DateTime(timezone=True), nullable=False),
        sa.CheckConstraint(
            "state IN ('ringing','accepted','declined','ended','expired')",
            name="ck_direct_calls_valid_state",
        ),
    )


def downgrade() -> None:
    op.drop_table("direct_calls")
