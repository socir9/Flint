"""Share legacy spool reservations across API instances."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20261013_0016"
down_revision: str | None = "20261013_0015"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "upload_resource_leases",
        sa.Column("token", sa.Uuid(), primary_key=True),
        sa.Column("reserved_bytes", sa.BigInteger(), nullable=False),
        sa.Column("expires_at", sa.DateTime(timezone=True), nullable=False),
        sa.CheckConstraint("reserved_bytes >= 0", name="reserved_bytes"),
    )
    op.create_index("ix_upload_resource_leases_expiry", "upload_resource_leases", ["expires_at"])


def downgrade() -> None:
    if op.get_bind().scalar(
        sa.text(
            "SELECT EXISTS (SELECT 1 FROM upload_resource_leases WHERE expires_at > clock_timestamp())"
        )
    ):
        raise RuntimeError("active spool reservations prevent downgrade")
    op.drop_table("upload_resource_leases")
