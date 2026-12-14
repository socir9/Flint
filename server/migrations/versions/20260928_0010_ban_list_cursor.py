"""Index active server bans for stable cursor pagination."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260928_0010"
down_revision: str | None = "20260928_0009"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_index(
        "ix_server_bans_active_cursor",
        "server_bans",
        ["server_id", "created_at", "id"],
        postgresql_where=sa.text("revoked_at IS NULL"),
    )


def downgrade() -> None:
    op.drop_index("ix_server_bans_active_cursor", table_name="server_bans")
