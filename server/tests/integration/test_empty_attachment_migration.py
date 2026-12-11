from __future__ import annotations

import asyncio
import sys
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import text

from orbitchat.config import Settings
from orbitchat.db.models import StorageObject
from orbitchat.db.session import Database
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community, _prepare, _upload

pytestmark = pytest.mark.integration


async def migrate(target: str, direction: str) -> int:
    process = await asyncio.create_subprocess_exec(
        sys.executable,
        "-m",
        "alembic",
        direction,
        target,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.STDOUT,
    )
    await process.communicate()
    assert process.returncode is not None
    return process.returncode


@pytest.mark.parametrize("data", [b"preserved existing object", b""])
async def test_size_migration_preserves_objects_and_refuses_destructive_downgrade(
    api_client: TestClient, integration_settings: Settings, data: bytes
) -> None:
    owner, _ = _account(api_client, "migration.owner")
    member, _ = _account(api_client, "migration.member")
    _, channel = _community(api_client, owner, member)
    prepared = _prepare(
        api_client,
        owner,
        channel,
        data,
        filename="migration.bin",
        content_type="application/octet-stream",
    )
    assert prepared.status_code == 201, prepared.text
    metadata = prepared.json()
    assert _upload(metadata, data, "migration.bin", "application/octet-stream") in {200, 204}
    completed = api_client.post(
        f"/api/v1/uploads/{metadata['id']}/complete", headers=authorization(owner), json={}
    )
    assert completed.status_code == 200, completed.text
    created = api_client.post(
        f"/api/v1/channels/{channel}/messages",
        headers={**authorization(owner), "Idempotency-Key": "migration-file"},
        json={"attachment_ids": [metadata["id"]]},
    )
    assert created.status_code == 201, created.text
    database = Database(integration_settings)
    try:
        head_before = await database.migration_heads()
        exit_code = await migrate("20260928_0012", "downgrade")
        assert exit_code == (0 if data else 1)
        # On refusal, earlier revisions in the downgrade had committed. The
        # failed size migration keeps its nonnegative-size constraints and head.
        expected = frozenset({"20260928_0012" if data else "20261009_0013"})
        assert await database.migration_heads() == expected
        assert await migrate("head", "upgrade") == 0
        assert await database.migration_heads() == head_before
        async with database.sessions() as session:
            assert await session.scalar(
                text("SELECT indisvalid FROM pg_index WHERE indexrelid = to_regclass(:index)"),
                {"index": "ix_outbox_events_pending_recipient_sequence"},
            )
            row = await session.get(StorageObject, UUID(metadata["id"]))
            assert row is not None
            assert row.actual_size == len(data) and row.expected_size == len(data)
        assert (
            api_client.get(completed.json()["download_path"], headers=authorization(member)).content
            == data
        )
    finally:
        assert await migrate("head", "upgrade") == 0
        await database.close()
