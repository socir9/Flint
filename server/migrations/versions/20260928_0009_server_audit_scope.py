"""Scope existing audit entries to servers and index authorized timeline filters."""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260928_0009"
down_revision: str | None = "20260928_0008"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.add_column("audit_logs", sa.Column("server_id", sa.Uuid(), nullable=True))
    op.create_foreign_key(
        op.f("fk_audit_logs_server_id_community_servers"),
        "audit_logs",
        "community_servers",
        ["server_id"],
        ["id"],
        ondelete="SET NULL",
    )
    for name, columns in (
        ("ix_audit_logs_server_time", ["server_id", "occurred_at", "id"]),
        ("ix_audit_logs_server_action_time", ["server_id", "action", "occurred_at", "id"]),
        ("ix_audit_logs_server_actor_time", ["server_id", "actor_id", "occurred_at", "id"]),
        (
            "ix_audit_logs_server_target_time",
            ["server_id", "target_type", "target_id", "occurred_at", "id"],
        ),
    ):
        op.create_index(name, "audit_logs", columns)
    for target_type, table in (
        ("server", "community_servers"),
        ("server_member", "server_members"),
        ("channel", "channels"),
        ("server_role", "server_roles"),
    ):
        server_column = "target.id" if target_type == "server" else "target.server_id"
        op.execute(
            f"UPDATE audit_logs AS audit SET server_id = {server_column} "
            f"FROM {table} AS target WHERE audit.target_type = '{target_type}' "
            "AND audit.target_id = target.id"
        )
    op.execute(
        "UPDATE audit_logs AS audit SET server_id = server.id "
        "FROM community_servers AS server WHERE audit.server_id IS NULL "
        "AND audit.metadata_safe ->> 'server_id' = server.id::text"
    )


def downgrade() -> None:
    for name in (
        "ix_audit_logs_server_target_time",
        "ix_audit_logs_server_actor_time",
        "ix_audit_logs_server_action_time",
        "ix_audit_logs_server_time",
    ):
        op.drop_index(name, table_name="audit_logs")
    op.drop_constraint(
        op.f("fk_audit_logs_server_id_community_servers"), "audit_logs", type_="foreignkey"
    )
    op.drop_column("audit_logs", "server_id")
