"""Persist multipart cleanup backoff and uncertain storage completion."""

import sqlalchemy as sa
from alembic import op

revision: str = "20261211_0019"
down_revision: str | None = "20261211_0018"
branch_labels: str | None = None
depends_on: str | None = None


def upgrade() -> None:
    op.add_column(
        "multipart_transfers",
        sa.Column("completion_pending", sa.Boolean(), nullable=False, server_default=sa.false()),
    )
    op.add_column(
        "multipart_transfers",
        sa.Column("cleanup_failures", sa.SmallInteger(), nullable=False, server_default="0"),
    )
    # Older workers could dispatch completion without recording it. Include terminal
    # tombstones from such attempts so they get the same reconciliation as new ones.
    op.execute(
        "UPDATE multipart_transfers SET completion_pending = true "
        "WHERE attempts > 0 AND finalized_at IS NULL "
        "AND state IN ('verifying', 'failed', 'cancelled')"
    )


def downgrade() -> None:
    # Hold the same lock as DROP COLUMN so no writer can schedule reconciliation
    # between the check and the schema change.
    op.execute("LOCK TABLE multipart_transfers IN ACCESS EXCLUSIVE MODE")
    op.execute(
        """
        DO $$
        BEGIN
            IF EXISTS (SELECT 1 FROM multipart_transfers WHERE completion_pending) THEN
                RAISE EXCEPTION 'Cannot downgrade 0019 with pending multipart completions'
                    USING HINT = 'Keep a backend that can reconcile pending completions';
            END IF;
        END;
        $$
        """
    )
    op.drop_column("multipart_transfers", "cleanup_failures")
    op.drop_column("multipart_transfers", "completion_pending")
