from __future__ import annotations

from datetime import UTC, datetime, timedelta
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import event, select

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.communities.common import member_response
from orbitchat.communities.server_service import ServerService
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    MessageAttachment,
    MultipartTransfer,
    ServerMember,
    StorageObject,
    UploadPurpose,
    UploadState,
    UserProfile,
)
from orbitchat.db.session import Database
from orbitchat.permissions.service import evaluate_permissions
from orbitchat.uploads.ready_orphans import candidates
from orbitchat.uploads.service import UploadService
from orbitchat.uploads.worker import MultipartWorker
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community

pytestmark = pytest.mark.integration


@pytest.mark.parametrize("target", ["channel", "server"])
async def test_cascade_retires_files_and_cleanup_retries_without_touching_references(
    api_client: TestClient,
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
    target: str,
) -> None:
    owner, owner_id = _account(api_client, "owner")
    member, _ = _account(api_client, "member")
    server, channel = _community(api_client, owner, member)
    _, other_channel = _community(api_client, owner, member)
    messages = []
    for index, channel_id in enumerate([channel, other_channel]):
        response = api_client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={**authorization(owner), "Idempotency-Key": str(index)},
            json={"content": "synthetic fixture"},
        )
        assert response.status_code == 201, response.text
        messages.append(UUID(response.json()["id"]))
    database = Database(integration_settings)
    ids = [uuid7() for _ in range(5)]
    now = datetime.now(UTC)
    try:
        async with database.sessions() as session:
            for storage_id in ids:
                session.add(
                    StorageObject(
                        id=storage_id,
                        owner_id=UUID(owner_id),
                        server_id=UUID(server),
                        bucket=integration_settings.minio_bucket,
                        object_key=f"fixture/{storage_id}",
                        display_filename="synthetic.bin",
                        claimed_content_type="application/octet-stream",
                        expected_size=1,
                        actual_size=1,
                        expected_checksum_sha256="0" * 64,
                        actual_checksum_sha256="0" * 64,
                        state=UploadState.READY,
                        purpose=UploadPurpose.ATTACHMENT,
                        created_at=now - timedelta(days=3),
                        completed_at=now - timedelta(days=2),
                        expires_at=now + timedelta(days=1),
                    )
                )
            await session.flush()
            # Legacy, multipart, and a deliberately shared profile reference.
            for position, storage_id in enumerate(ids[:4]):
                session.add(
                    MessageAttachment(
                        message_id=messages[0] if position < 3 else messages[1],
                        storage_object_id=storage_id,
                        file_name="synthetic.bin",
                        content_type="application/octet-stream",
                        size=1,
                        checksum_sha256="0" * 64,
                        position=position,
                    )
                )
            profile = await session.get(UserProfile, UUID(owner_id))
            assert profile is not None
            profile.avatar_storage_id = ids[2]
            session.add(
                MultipartTransfer(
                    upload_id=ids[1],
                    owner_id=UUID(owner_id),
                    client_nonce=uuid7(),
                    storage_upload_id="synthetic-upload",
                    part_size=5 * 1024 * 1024,
                    state="ready",
                    verified_bytes=1,
                    attempts=1,
                    finalized_at=now,
                )
            )
            await session.commit()
        response = api_client.delete(
            f"/api/v1/{'channels/' + channel if target == 'channel' else 'servers/' + server}",
            headers=authorization(owner),
        )
        assert response.status_code == 204, response.text
        async with database.sessions() as session:
            objects = [await session.get(StorageObject, storage_id) for storage_id in ids]
            assert [obj.state for obj in objects if obj is not None] == [
                UploadState.DELETED,
                UploadState.DELETED,
                UploadState.READY,
                UploadState.READY,
                UploadState.READY,
            ]
            found = await candidates(session, before=now - timedelta(days=1))
            assert [row.id for row in found] == [ids[4]]
            assert objects[4] is not None and objects[4].state == UploadState.READY
        fail = True
        deleted: list[str] = []

        async def remove(self: StorageAdapter, key: str) -> None:
            if fail and key == f"fixture/{ids[0]}":
                raise OSError("simulated storage outage")
            deleted.append(key)

        async def sessions(self: StorageAdapter, key: str) -> list:
            return []

        async def abort(self: StorageAdapter, key: str, upload_id: str) -> None:
            pass

        monkeypatch.setattr(StorageAdapter, "delete", remove)
        monkeypatch.setattr(StorageAdapter, "multipart_sessions", sessions)
        monkeypatch.setattr(StorageAdapter, "abort_multipart", abort)
        storage = api_client.app.state.resources.storage
        async with database.sessions() as session:
            service = UploadService(
                session, storage, api_client.app.state.resources.scanner, integration_settings
            )
            assert await service.cleanup_abandoned() == 0
            fail = False
            assert await service.cleanup_abandoned() == 1
        assert await MultipartWorker(database, storage, integration_settings).cleanup_once() == 1
        assert set(deleted) == {f"fixture/{i}" for i in ids[:2]}
        async with database.sessions() as session:
            for storage_id in ids[:2]:
                row = await session.get(StorageObject, storage_id)
                assert row is not None and row.deleted_at is not None
    finally:
        await database.close()


@pytest.mark.parametrize("extra_members", [0, 8])
async def test_member_list_batches_queries_preserving_snapshots(
    api_client: TestClient,
    integration_settings: Settings,
    extra_members: int,
) -> None:
    owner, owner_id = _account(api_client, "owner")
    member, _ = _account(api_client, "member")
    server, _ = _community(api_client, owner, member)
    invite = api_client.post(
        f"/api/v1/servers/{server}/invites", headers=authorization(owner), json={}
    ).json()
    for index in range(extra_members):
        token, _ = _account(api_client, f"extra{index}")
        joined = api_client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=authorization(token)
        )
        assert joined.status_code == 200
    database = Database(integration_settings)
    counts: list[int] = []
    counter = [0]

    def count(*args: object) -> None:
        counter[0] += 1

    event.listen(database.engine.sync_engine, "before_cursor_execute", count)
    try:
        async with database.sessions() as session:
            # Original implementation on the same small fixture, including auth.
            await evaluate_permissions(session, server_id=UUID(server), user_id=UUID(owner_id))
            members = list(
                await session.scalars(
                    select(ServerMember)
                    .where(ServerMember.server_id == UUID(server))
                    .order_by(ServerMember.joined_at, ServerMember.id)
                )
            )
            original = [await member_response(session, item) for item in members]
            counts.append(counter[0])
        counter[0] = 0
        async with database.sessions() as session:
            result = await ServerService(session).list_members(UUID(owner_id), UUID(server))
            counts.append(counter[0])
        assert result == original
        assert counts == [9 + 2 * extra_members, 6]
        print(
            f"member-list measurement: N={2 + extra_members} "
            f"SQL before={counts[0]} after={counts[1]}"
        )
    finally:
        event.remove(database.engine.sync_engine, "before_cursor_execute", count)
        await database.close()


@pytest.mark.parametrize("target", ["channel", "server"])
async def test_cascade_locks_messages_before_event_streams(
    api_client: TestClient,
    integration_settings: Settings,
    target: str,
) -> None:
    import asyncio

    from orbitchat.api.dependencies import authenticate_access_token
    from orbitchat.communities.channel_service import ChannelService
    from orbitchat.db.models import Message
    from orbitchat.db.session import CancellationSafeAsyncSession
    from orbitchat.realtime.outbox import enqueue_event

    owner, owner_id = _account(api_client, "owner")
    member, _ = _account(api_client, "member")
    server, channel = _community(api_client, owner, member)
    message = api_client.post(
        f"/api/v1/channels/{channel}/messages",
        headers={**authorization(owner), "Idempotency-Key": "lock-order"},
        json={"content": "synthetic"},
    ).json()
    database = Database(integration_settings)
    entered = asyncio.Event()

    class GatedSession(CancellationSafeAsyncSession):
        async def execute(self, statement, *args, **kwargs):
            if "FROM messages" in str(statement) and "FOR UPDATE" in str(statement):
                entered.set()
            return await super().execute(statement, *args, **kwargs)

    task = None
    try:
        async with database.sessions() as writer:
            await writer.scalar(
                select(Message).where(Message.id == UUID(message["id"])).with_for_update()
            )

            async def remove() -> None:
                async with GatedSession(database.engine, expire_on_commit=False) as session:
                    context = await authenticate_access_token(owner, session, integration_settings)
                    if target == "server":
                        await ServerService(session).delete(context, UUID(server), "lock-test")
                    else:
                        await ChannelService(session).delete(context, UUID(channel), "lock-test")

            task = asyncio.create_task(remove())
            await asyncio.wait_for(entered.wait(), 2)
            assert not task.done()
            await asyncio.wait_for(
                enqueue_event(
                    writer,
                    recipient_user_id=UUID(owner_id),
                    event_type="measurement.lock",
                    occurred_at=datetime.now(UTC),
                    data={},
                ),
                2,
            )
            await writer.commit()
        await asyncio.wait_for(task, 2)
    finally:
        if task is not None and not task.done():
            task.cancel()
            await asyncio.gather(task, return_exceptions=True)
        await database.close()
