"""Direct recipient watermarks."""

import sqlalchemy as sa
from alembic import op

revision = "20261212_0020"
down_revision = "20261211_0019"
table = "direct_conversation_participants"


def upgrade() -> None:
    op.add_column(table, sa.Column("delivered_id", sa.Uuid()))
    op.add_column(table, sa.Column("delivered_created_at", sa.DateTime(timezone=True)))


def downgrade() -> None:
    if op.get_bind().scalar(
        sa.text(
            "SELECT EXISTS (SELECT 1 FROM direct_conversation_participants WHERE delivered_id IS NOT NULL)"
        )
    ):
        raise RuntimeError("Retain schema while delivery markers exist")
    op.drop_column(table, "delivered_created_at")
    op.drop_column(table, "delivered_id")
