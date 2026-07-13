"""add upload inspection metadata and attachment ordering

Revision ID: 20260713_0002
Revises: 20260713_0001
Created: 2026-07-13 12:10:00.000000
"""

from collections.abc import Sequence

import sqlalchemy as sa
from alembic import op

revision: str = "20260713_0002"
down_revision: str | None = "20260713_0001"
branch_labels: str | Sequence[str] | None = None
depends_on: str | Sequence[str] | None = None


def upgrade() -> None:
    op.add_column("storage_objects", sa.Column("server_id", sa.Uuid(), nullable=True))
    op.add_column("storage_objects", sa.Column("scope_key", sa.String(length=38), nullable=True))
    op.add_column("storage_objects", sa.Column("image_width", sa.Integer(), nullable=True))
    op.add_column("storage_objects", sa.Column("image_height", sa.Integer(), nullable=True))
    op.add_column("storage_objects", sa.Column("audio_duration_ms", sa.Integer(), nullable=True))
    op.add_column("storage_objects", sa.Column("audio_codec", sa.String(length=32), nullable=True))
    op.add_column("storage_objects", sa.Column("waveform", sa.JSON(), nullable=True))
    op.create_foreign_key(
        "fk_storage_objects_server_id_community_servers",
        "storage_objects",
        "community_servers",
        ["server_id"],
        ["id"],
        ondelete="SET NULL",
    )
    op.create_check_constraint(
        op.f("ck_storage_objects_complete_image_dimensions"),
        "storage_objects",
        "(image_width IS NULL AND image_height IS NULL) OR (image_width > 0 AND image_height > 0)",
    )
    op.create_check_constraint(
        op.f("ck_storage_objects_positive_audio_duration"),
        "storage_objects",
        "audio_duration_ms IS NULL OR audio_duration_ms > 0",
    )
    op.create_check_constraint(
        op.f("ck_storage_objects_storage_waveform_limit"),
        "storage_objects",
        "waveform IS NULL OR CASE WHEN json_typeof(waveform) = 'array' "
        "THEN json_array_length(waveform) <= 256 ELSE false END",
    )
    op.drop_constraint(
        op.f("ck_voice_message_metadata_waveform_limit"),
        "voice_message_metadata",
        type_="check",
    )
    op.create_check_constraint(
        op.f("ck_voice_message_metadata_waveform_limit"),
        "voice_message_metadata",
        "waveform IS NULL OR CASE WHEN json_typeof(waveform) = 'array' "
        "THEN json_array_length(waveform) <= 256 ELSE false END",
    )
    op.create_index(
        "ix_storage_objects_server_state",
        "storage_objects",
        ["server_id", "state", "created_at"],
        unique=False,
    )

    op.add_column(
        "message_attachments",
        sa.Column("position", sa.Integer(), nullable=True),
    )
    op.execute(
        sa.text(
            "WITH ranked AS ("
            " SELECT id, row_number() OVER (PARTITION BY message_id ORDER BY id) - 1 AS position"
            " FROM message_attachments"
            ") UPDATE message_attachments AS attachment"
            " SET position = ranked.position FROM ranked WHERE attachment.id = ranked.id"
        )
    )
    op.alter_column("message_attachments", "position", nullable=False)
    op.create_check_constraint(
        op.f("ck_message_attachments_nonnegative_position"),
        "message_attachments",
        "position >= 0",
    )
    op.create_unique_constraint(
        "uq_message_attachments_message_position",
        "message_attachments",
        ["message_id", "position"],
    )


def downgrade() -> None:
    op.drop_constraint(
        "uq_message_attachments_message_position", "message_attachments", type_="unique"
    )
    op.drop_constraint(
        op.f("ck_message_attachments_nonnegative_position"),
        "message_attachments",
        type_="check",
    )
    op.drop_column("message_attachments", "position")

    op.drop_constraint(
        op.f("ck_voice_message_metadata_waveform_limit"),
        "voice_message_metadata",
        type_="check",
    )
    op.create_check_constraint(
        op.f("ck_voice_message_metadata_waveform_limit"),
        "voice_message_metadata",
        "waveform IS NULL OR json_array_length(waveform) <= 256",
    )

    op.drop_index("ix_storage_objects_server_state", table_name="storage_objects")
    op.drop_constraint(
        op.f("ck_storage_objects_storage_waveform_limit"),
        "storage_objects",
        type_="check",
    )
    op.drop_constraint(
        op.f("ck_storage_objects_positive_audio_duration"),
        "storage_objects",
        type_="check",
    )
    op.drop_constraint(
        op.f("ck_storage_objects_complete_image_dimensions"),
        "storage_objects",
        type_="check",
    )
    op.drop_constraint(
        "fk_storage_objects_server_id_community_servers", "storage_objects", type_="foreignkey"
    )
    op.drop_column("storage_objects", "waveform")
    op.drop_column("storage_objects", "audio_codec")
    op.drop_column("storage_objects", "audio_duration_ms")
    op.drop_column("storage_objects", "image_height")
    op.drop_column("storage_objects", "image_width")
    op.drop_column("storage_objects", "scope_key")
    op.drop_column("storage_objects", "server_id")
