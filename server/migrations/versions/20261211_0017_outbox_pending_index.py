"""Index the unpublished recipient streams for discovery and ordered claims."""

import sqlalchemy as sa
from alembic import op

revision: str = "20261211_0017"
down_revision: str | None = "20261013_0016"
branch_labels: str | None = None
depends_on: str | None = None

_INDEX = "ix_outbox_events_pending_recipient_sequence"


def upgrade() -> None:
    with op.get_context().autocommit_block():
        if not op.get_context().as_sql:
            invalid = op.get_bind().scalar(
                sa.text(
                    "SELECT NOT indisvalid FROM pg_index WHERE indexrelid = to_regclass(:name)"
                ),
                {"name": _INDEX},
            )
            if invalid:
                op.drop_index(_INDEX, table_name="outbox_events", postgresql_concurrently=True)
        op.create_index(
            _INDEX,
            "outbox_events",
            ["recipient_user_id", "sequence"],
            postgresql_where=sa.text("published_at IS NULL"),
            postgresql_concurrently=True,
            if_not_exists=True,
        )


def downgrade() -> None:
    with op.get_context().autocommit_block():
        op.drop_index(
            _INDEX, table_name="outbox_events", postgresql_concurrently=True, if_exists=True
        )
