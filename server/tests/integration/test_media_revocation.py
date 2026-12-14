from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select, update

from orbitchat.adapters.livekit import LiveKitAdapter, LiveParticipant
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import AccountState, MediaEviction, Permission, User
from orbitchat.db.session import Database
from orbitchat.media.rooms import direct_call_room
from orbitchat.moderation.evictions import VoiceEvictionWorker, media_participant_allowed
from tests.helpers import NEW_PASSWORD, PASSWORD, authorization
from tests.integration.test_media_api import (
    _account,
    _direct_conversation,
    _media_token,
    _signed_webhook,
    _voice_community,
)

pytestmark = pytest.mark.integration


@pytest.mark.parametrize("action", ["logout", "logout-all", "terminate", "password"])
async def test_auth_revocation_queues_only_affected_device_rooms(
    api_client: TestClient,
    integration_settings: Settings,
    action: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    owner, _ = _account(api_client, "owner")
    member, _ = _account(api_client, "member")
    _, channel, _ = _voice_community(api_client, owner, member)
    first = _media_token(api_client, member, "voice_channel", channel["id"], []).json()
    second_login = api_client.post(
        "/api/v1/auth/login",
        json={
            "username": "member",
            "password": PASSWORD,
            "device_name": "second",
        },
    ).json()
    second = _media_token(
        api_client, second_login["access_token"], "voice_channel", channel["id"], []
    ).json()
    owner_room = _media_token(api_client, owner, "voice_channel", channel["id"], []).json()
    headers = authorization(member)
    if action == "terminate":
        sid = next(
            i["id"]
            for i in api_client.get("/api/v1/auth/sessions", headers=headers).json()["items"]
            if i["current"]
        )
        response = api_client.delete(f"/api/v1/auth/sessions/{sid}", headers=headers)
    elif action == "password":
        response = api_client.post(
            "/api/v1/auth/change-password",
            headers=headers,
            json={"current_password": PASSWORD, "new_password": NEW_PASSWORD},
        )
    else:
        response = api_client.post(f"/api/v1/auth/{action}", headers=headers)
    assert response.status_code == 204, response.text
    expected = {first["participant_identity"]}
    if action == "logout-all":
        expected.add(second["participant_identity"])
    elif action == "password":
        expected = {second["participant_identity"]}
    database = Database(integration_settings)
    removed: list[str] = []
    fail = True

    async def remove(self: LiveKitAdapter, *, room_name: str, participant_identity: str) -> None:
        if fail:
            raise ConnectionError("simulated SFU outage")
        removed.append(participant_identity)

    monkeypatch.setattr(LiveKitAdapter, "remove_participant", remove)
    try:
        async with database.sessions() as session:
            queued = list(await session.scalars(select(MediaEviction)))
            assert {row.participant_identity for row in queued} == expected
            assert owner_room["participant_identity"] not in expected
        worker = VoiceEvictionWorker(database, LiveKitAdapter(integration_settings), poll_seconds=1)
        assert await worker.run_once() == 0
        async with database.sessions() as session:
            assert all(
                row.completed_at is None and row.attempts == 1
                for row in await session.scalars(select(MediaEviction))
            )
            await session.execute(update(MediaEviction).values(next_attempt_at=datetime.now(UTC)))
            await session.commit()
        fail = False
        assert await worker.run_once() == len(expected)
        assert set(removed) == expected
    finally:
        await database.close()


async def test_reconciliation_checks_live_sources_account_and_rejoining_revoked_sid(
    api_client: TestClient,
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    owner, _ = _account(api_client, "owner")
    member, member_id = _account(api_client, "member")
    _, channel, membership = _voice_community(api_client, owner, member)
    issued = _media_token(
        api_client, member, "voice_channel", channel["id"], ["microphone", "camera", "screen_share"]
    ).json()
    room, identity = issued["room_name"], issued["participant_identity"]
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            assert await media_participant_allowed(
                session, room, identity, frozenset({"camera", "screen_share"})
            )
        for settings, source in [
            ({"video_enabled": False}, "camera"),
            ({"screen_share_enabled": False}, "screen_share"),
        ]:
            response = api_client.patch(
                f"/api/v1/channels/{channel['id']}",
                headers=authorization(owner),
                json={"media_settings": settings},
            )
            assert response.status_code == 200, response.text
            async with database.sessions() as session:
                assert not await media_participant_allowed(
                    session, room, identity, frozenset({source})
                )
                assert await media_participant_allowed(session, room, identity, frozenset())
        denied = api_client.put(
            f"/api/v1/channels/{channel['id']}/permission-overrides/member/{membership['id']}",
            headers=authorization(owner),
            json={"deny_permissions": int(Permission.SPEAK | Permission.STREAM)},
        )
        assert denied.status_code == 200
        async with database.sessions() as session:
            assert not await media_participant_allowed(
                session, room, identity, frozenset({"microphone"})
            )
            assert not await media_participant_allowed(
                session, room, identity, frozenset({"screen_share_audio"})
            )
        async with database.sessions() as session:
            await session.execute(
                update(User).where(User.id == UUID(member_id)).values(state=AccountState.DISABLED)
            )
            await session.commit()
        async with database.sessions() as session:
            assert not await media_participant_allowed(session, room, identity, frozenset())
        async with database.sessions() as session:
            await session.execute(
                update(User).where(User.id == UUID(member_id)).values(state=AccountState.ACTIVE)
            )
            await session.commit()
        api_client.post("/api/v1/auth/logout", headers=authorization(member))

        # A still-valid old SFU token can reconnect on self-hosted LiveKit. The
        # signed webhook must queue it again instead of trusting its old grant.
        async def remove(self: LiveKitAdapter, **kwargs: str) -> None:
            raise ConnectionError("simulated SFU outage")

        monkeypatch.setattr(LiveKitAdapter, "remove_participant", remove)
        body, headers = _signed_webhook(
            integration_settings,
            {
                "id": str(uuid7()),
                "event": "participant_joined",
                "createdAt": int(datetime.now(UTC).timestamp()),
                "room": {"name": room},
                "participant": {"identity": identity},
            },
        )
        assert (
            api_client.post(
                "/api/v1/media/webhooks/livekit", content=body, headers=headers
            ).status_code
            == 204
        )

        async def listed(self: LiveKitAdapter, *, room_prefix: str) -> list[LiveParticipant]:
            assert room_prefix == "oc_v1_"
            return [LiveParticipant(room, identity, frozenset())]

        monkeypatch.setattr(LiveKitAdapter, "list_room_participants", listed)
        worker = VoiceEvictionWorker(database, LiveKitAdapter(integration_settings), poll_seconds=1)
        assert await worker.reconcile_once() == 0  # Existing durable request deduplicated.
        async with database.sessions() as session:
            rows = list(await session.scalars(select(MediaEviction)))
            assert len(rows) == 1 and rows[0].completed_at is None
    finally:
        await database.close()


@pytest.mark.parametrize("action", ["block", "end"])
async def test_direct_call_block_or_end_revokes_both_participants(
    api_client: TestClient,
    integration_settings: Settings,
    action: str,
) -> None:
    first, _ = _account(api_client, "first")
    second, second_id = _account(api_client, "second")
    conversation = _direct_conversation(api_client, first, second)
    call_id = str(uuid7())
    for token, command in [(first, "start"), (second, "accept")]:
        response = api_client.post(
            f"/api/v1/media/direct-calls/{conversation}",
            headers=authorization(token),
            json={"call_id": call_id, "action": command},
        )
        assert response.status_code == 200, response.text
    grants = [
        _media_token(api_client, token, "direct_call", conversation, ["microphone"]).json()
        for token in (first, second)
    ]
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            assert await media_participant_allowed(
                session, grants[0]["room_name"], grants[0]["participant_identity"], frozenset()
            )
            assert not await media_participant_allowed(
                session,
                direct_call_room(UUID(conversation)),
                grants[0]["participant_identity"],
                frozenset(),
            )
    finally:
        await database.close()
    if action == "block":
        response = api_client.post(f"/api/v1/blocks/{second_id}", headers=authorization(first))
        assert response.status_code == 204
    else:
        response = api_client.post(
            f"/api/v1/media/direct-calls/{conversation}",
            headers=authorization(first),
            json={"call_id": call_id, "action": "end"},
        )
        assert response.status_code == 200
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            queued = list(await session.scalars(select(MediaEviction)))
            assert {row.participant_identity for row in queued} == {
                grant["participant_identity"] for grant in grants
            }
            for grant in grants:
                assert not await media_participant_allowed(
                    session,
                    grant["room_name"],
                    grant["participant_identity"],
                    frozenset({"microphone"}),
                )
    finally:
        await database.close()


@pytest.mark.parametrize(
    "retained", [True, False], ids=["newer-listener-grant", "grants-retained-away"]
)
@pytest.mark.parametrize(
    "capability", ["camera", "omitted", "unrestricted", "receive_only", "unknown"]
)
async def test_join_checks_signed_participant_sources_not_latest_grant(
    api_client: TestClient,
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
    retained: bool,
    capability: str,
) -> None:
    from sqlalchemy import delete

    from orbitchat.db.models import MediaParticipant, MediaRoomGrant

    owner, _ = _account(api_client, "owner")
    member, member_id = _account(api_client, "member")
    _, channel, membership = _voice_community(api_client, owner, member)
    broad = _media_token(api_client, member, "voice_channel", channel["id"], ["camera"]).json()
    denied = api_client.put(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{membership['id']}",
        headers=authorization(owner),
        json={"deny_permissions": int(Permission.SPEAK | Permission.STREAM)},
    )
    assert denied.status_code == 200
    listener = _media_token(api_client, member, "voice_channel", channel["id"], [])
    assert listener.status_code == 201, listener.text
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            if not retained:
                await session.execute(
                    delete(MediaRoomGrant).where(MediaRoomGrant.user_id == UUID(member_id))
                )
                await session.commit()
            else:
                latest = await session.scalar(
                    select(MediaRoomGrant)
                    .where(MediaRoomGrant.user_id == UUID(member_id))
                    .order_by(MediaRoomGrant.expires_at.desc())
                    .limit(1)
                )
                assert latest is not None and latest.publish_sources == []

        async def unavailable(self: LiveKitAdapter, **kwargs: str) -> None:
            raise ConnectionError("simulated SFU outage")

        monkeypatch.setattr(LiveKitAdapter, "remove_participant", unavailable)
        participant = {"identity": broad["participant_identity"]}
        permissions = {
            "camera": {"canPublish": True, "canPublishSources": ["CAMERA"]},
            "unrestricted": {"canPublish": True},
            "receive_only": {"canPublish": False},
            "unknown": {"canPublish": True, "canPublishSources": [999]},
        }
        if capability in permissions:
            participant["permission"] = permissions[capability]
        body, headers = _signed_webhook(
            integration_settings,
            {
                "id": str(uuid7()),
                "event": "participant_joined",
                "createdAt": int(datetime.now(UTC).timestamp()),
                "room": {"name": broad["room_name"]},
                "participant": participant,
            },
        )
        response = api_client.post("/api/v1/media/webhooks/livekit", content=body, headers=headers)
        assert response.status_code == 204, response.text
        async with database.sessions() as session:
            queued = list(await session.scalars(select(MediaEviction)))
            participants = list(await session.scalars(select(MediaParticipant)))
            if capability == "receive_only":
                assert queued == []
                assert len(participants) == int(retained)
            else:
                assert len(queued) == 1
                assert queued[0].participant_identity == broad["participant_identity"]
                assert queued[0].completed_at is None and queued[0].attempts == 1
                assert participants == []
    finally:
        await database.close()
