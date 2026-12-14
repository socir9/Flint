"""Version reaction snapshots and index paginated reactions and reply references."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260909_0005"
down_revision: str | None = "20260905_0004"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.add_column(
        "messages",
        sa.Column("reactions_revision", sa.Integer(), nullable=False, server_default="0"),
    )
    op.create_index("ix_messages_reply_to_id", "messages", ["reply_to_id"])
    op.create_index(
        "ix_message_reactions_users", "message_reactions", ["message_id", "emoji", "user_id"]
    )


def downgrade() -> None:
    op.drop_index("ix_message_reactions_users", table_name="message_reactions")
    op.drop_index("ix_messages_reply_to_id", table_name="messages")
    op.drop_column("messages", "reactions_revision")
