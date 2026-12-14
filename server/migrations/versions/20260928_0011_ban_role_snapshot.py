"""Retain ban-target hierarchy for later unban authorization."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260928_0011"
down_revision: str | None = "20260928_0010"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.add_column("server_bans", sa.Column("target_role_position", sa.Integer(), nullable=True))
    op.create_check_constraint(
        op.f("ck_server_bans_nonnegative_target_role_position"),
        "server_bans",
        "target_role_position IS NULL OR target_role_position >= 0",
    )


def downgrade() -> None:
    op.drop_constraint(
        op.f("ck_server_bans_nonnegative_target_role_position"), "server_bans", type_="check"
    )
    op.drop_column("server_bans", "target_role_position")
