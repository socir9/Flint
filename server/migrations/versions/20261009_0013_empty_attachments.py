"""Allow zero-byte attachment objects without modifying existing rows."""

from collections.abc import Sequence

from alembic import op

revision: str = "20261009_0013"
down_revision: str | None = "20260928_0012"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.drop_constraint(
        op.f("ck_storage_objects_positive_expected_size"), "storage_objects", type_="check"
    )
    op.drop_constraint(
        op.f("ck_storage_objects_positive_actual_size"), "storage_objects", type_="check"
    )
    op.drop_constraint(
        op.f("ck_message_attachments_positive_size"), "message_attachments", type_="check"
    )
    op.create_check_constraint("nonnegative_expected_size", "storage_objects", "expected_size >= 0")
    op.create_check_constraint(
        "nonnegative_actual_size", "storage_objects", "actual_size IS NULL OR actual_size >= 0"
    )
    op.create_check_constraint("nonnegative_size", "message_attachments", "size >= 0")


def downgrade() -> None:
    # Add old constraints before dropping replacements. If empty files exist, the
    # transaction fails atomically; never delete/rewrite user data for a rollback.
    op.create_check_constraint("positive_expected_size", "storage_objects", "expected_size > 0")
    op.create_check_constraint(
        "positive_actual_size", "storage_objects", "actual_size IS NULL OR actual_size > 0"
    )
    op.create_check_constraint("positive_size", "message_attachments", "size > 0")
    op.drop_constraint(
        op.f("ck_storage_objects_nonnegative_expected_size"), "storage_objects", type_="check"
    )
    op.drop_constraint(
        op.f("ck_storage_objects_nonnegative_actual_size"), "storage_objects", type_="check"
    )
    op.drop_constraint(
        op.f("ck_message_attachments_nonnegative_size"), "message_attachments", type_="check"
    )
