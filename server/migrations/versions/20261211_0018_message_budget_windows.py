"""Keep the message admission window in the mutation's database transaction."""

import sqlalchemy as sa
from alembic import op

revision: str = "20261211_0018"
down_revision: str | None = "20261211_0017"
branch_labels: str | None = None
depends_on: str | None = None


def upgrade() -> None:
    op.create_table(
        "message_budget_windows",
        sa.Column("user_id", sa.Uuid(), nullable=False),
        sa.Column("reset_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("consumed", sa.Integer(), nullable=False),
        sa.CheckConstraint(
            "consumed > 0", name=op.f("ck_message_budget_windows_positive_consumed")
        ),
        sa.ForeignKeyConstraint(
            ["user_id"],
            ["users.id"],
            name=op.f("fk_message_budget_windows_user_id_users"),
            ondelete="CASCADE",
        ),
        sa.PrimaryKeyConstraint("user_id", name=op.f("pk_message_budget_windows")),
    )


def downgrade() -> None:
    op.drop_table("message_budget_windows")
