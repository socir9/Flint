"""Persist resumable multipart sessions and recoverable verification leases."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20261013_0015"
down_revision: str | None = "20261012_0014"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.create_table(
        "multipart_transfers",
        sa.Column(
            "upload_id",
            sa.Uuid(),
            sa.ForeignKey("storage_objects.id", ondelete="CASCADE"),
            primary_key=True,
        ),
        sa.Column(
            "owner_id", sa.Uuid(), sa.ForeignKey("users.id", ondelete="CASCADE"), nullable=False
        ),
        sa.Column("client_nonce", sa.Uuid(), nullable=False),
        sa.Column("storage_upload_id", sa.String(512), nullable=False),
        sa.Column("part_size", sa.BigInteger(), nullable=False),
        sa.Column("state", sa.String(16), nullable=False),
        sa.Column("verified_bytes", sa.BigInteger(), nullable=False),
        sa.Column("error_code", sa.String(64)),
        sa.Column("lease_token", sa.Uuid()),
        sa.Column("lease_until", sa.DateTime(timezone=True)),
        sa.Column("retry_at", sa.DateTime(timezone=True)),
        sa.Column("attempts", sa.Integer(), nullable=False),
        sa.Column("finalized_at", sa.DateTime(timezone=True)),
        sa.UniqueConstraint("owner_id", "client_nonce", name="uq_multipart_owner_nonce"),
        sa.CheckConstraint("part_size >= 5242880 AND part_size <= 5368709120", name="part_size"),
        sa.CheckConstraint("verified_bytes >= 0", name="verified_bytes"),
        sa.CheckConstraint(
            "state IN ('uploading','verifying','ready','failed','cancelled')", name="state"
        ),
    )
    op.create_index(
        "ix_multipart_jobs", "multipart_transfers", ["state", "retry_at", "lease_until"]
    )


def downgrade() -> None:
    # Operational rollback must finish/abort active v2 sessions before downgrading.
    connection = op.get_bind()
    if connection.scalar(
        sa.text(
            "SELECT EXISTS (SELECT 1 FROM multipart_transfers WHERE state IN ('uploading','verifying'))"
        )
    ):
        raise RuntimeError("active multipart transfers prevent downgrade")
    op.drop_table("multipart_transfers")
