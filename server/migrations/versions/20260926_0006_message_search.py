"""Index accessible message search by text, scope, author and time."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260926_0006"
down_revision: str | None = "20260909_0005"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    # pg_trgm is a trusted extension, so the database owner may create it.
    op.execute("CREATE EXTENSION IF NOT EXISTS pg_trgm")
    op.create_index(
        "ix_messages_content_trgm",
        "messages",
        ["content"],
        postgresql_using="gin",
        postgresql_ops={"content": "gin_trgm_ops"},
        postgresql_where=sa.text("deleted_at IS NULL"),
    )
    op.create_index("ix_messages_scope_created", "messages", ["scope_key", "created_at", "id"])
    op.create_index("ix_messages_author_created", "messages", ["author_id", "created_at", "id"])


def downgrade() -> None:
    op.drop_index("ix_messages_author_created", table_name="messages")
    op.drop_index("ix_messages_scope_created", table_name="messages")
    op.drop_index("ix_messages_content_trgm", table_name="messages")
