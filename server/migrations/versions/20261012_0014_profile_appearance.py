"""Public profile pill appearance; existing users retain unset server preferences."""

import sqlalchemy as sa
from alembic import op

revision = "20261012_0014"
down_revision = "20261009_0013"
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.add_column("user_profiles", sa.Column("pill_style", sa.Integer(), nullable=True))
    op.add_column("user_profiles", sa.Column("pill_secondary_color", sa.String(7), nullable=True))
    op.create_check_constraint(
        "pill_style_range", "user_profiles", "pill_style IS NULL OR pill_style BETWEEN 0 AND 2"
    )
    op.create_check_constraint(
        "pill_secondary_color_hex",
        "user_profiles",
        "pill_secondary_color IS NULL OR pill_secondary_color ~ '^#[0-9A-Fa-f]{6}$'",
    )


def downgrade() -> None:
    op.drop_constraint(
        op.f("ck_user_profiles_pill_secondary_color_hex"), "user_profiles", type_="check"
    )
    op.drop_constraint(op.f("ck_user_profiles_pill_style_range"), "user_profiles", type_="check")
    op.drop_column("user_profiles", "pill_secondary_color")
    op.drop_column("user_profiles", "pill_style")
