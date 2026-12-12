from datetime import UTC, datetime, timedelta
from uuid import UUID

import pytest
from fastapi.testclient import TestClient

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import MultipartTransfer, StorageObject, UploadState
from orbitchat.db.session import Database
from tests.integration.test_empty_attachment_migration import migrate
from tests.integration.test_multipart_api import _account, _community, prepare

pytestmark = pytest.mark.integration


@pytest.mark.parametrize("pending", [True, False], ids=["unresolved", "settled"])
async def test_multipart_0019_downgrade_preserves_unresolved_reconciliation(
    integration_settings: Settings, pending: bool
) -> None:
    settings = integration_settings.model_copy(update={"malware_scanner_mode": "disabled"})
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "rollback.pending.owner")
        member, _ = _account(client, "rollback.pending.member")
        _, channel = _community(client, owner, member)
        created = prepare(client, owner, channel, b"multipart rollback fixture")
        upload_id = UUID(created["upload"]["id"])
    now = datetime.now(UTC)
    retry_at = now + timedelta(minutes=15)
    database = Database(settings)
    try:
        head_before = await database.migration_heads()
        async with database.sessions() as session, session.begin():
            upload = await session.get(StorageObject, upload_id, with_for_update=True)
            transfer = await session.get(MultipartTransfer, upload_id, with_for_update=True)
            assert upload is not None and transfer is not None
            upload.state = UploadState.DELETED
            upload.deleted_at = now
            transfer.state = "cancelled"
            transfer.attempts = 2
            transfer.finalized_at = now
            transfer.retry_at = retry_at
            transfer.completion_pending = pending
            transfer.cleanup_failures = 2

        assert await migrate("20261211_0018", "downgrade") == int(pending)
        expected = frozenset({"20261211_0019" if pending else "20261211_0018"})
        assert await database.migration_heads() == expected

        assert await migrate("head", "upgrade") == 0
        assert await database.migration_heads() == head_before
        async with database.sessions() as session:
            transfer = await session.get(MultipartTransfer, upload_id)
            assert transfer is not None
            assert transfer.finalized_at == now and transfer.retry_at == retry_at
            assert transfer.completion_pending is pending
            assert transfer.cleanup_failures == (2 if pending else 0)
    finally:
        assert await migrate("head", "upgrade") == 0
        await database.close()
