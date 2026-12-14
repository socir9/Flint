from __future__ import annotations

import base64
import hashlib
import json
from collections.abc import Iterator
from datetime import UTC, datetime, timedelta
from typing import Any
from urllib.parse import quote
from urllib.request import urlopen
from uuid import UUID, uuid4

import pytest
from fastapi.testclient import TestClient
from livekit import api
from sqlalchemy import func, select, update

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    MediaParticipant,
    MediaParticipantState,
    MediaRoomGrant,
    MediaWebhookEvent,
    OutboxEvent,
    Permission,
)
from orbitchat.db.session import Database
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


@pytest.fixture
def media_client(integration_settings: Settings) -> Iterator[TestClient]:
    settings = integration_settings.model_copy(
        update={
            "media_token_rate_limit_attempts": 20,
            "livekit_webhook_max_bytes": 1024,
            "livekit_public_url": "ws://livekit:7880",
        }
    )
    with TestClient(create_app(settings)) as client:
        yield client


def _account(client: TestClient, username: str) -> tuple[str, str]:
    token, _, _ = register(client, username)
    user_id = client.get("/api/v1/users/me", headers=authorization(token)).json()["id"]
    return token, str(user_id)


def _voice_community(
    client: TestClient, owner_token: str, member_token: str
) -> tuple[dict[str, Any], dict[str, Any], dict[str, Any]]:
    headers = authorization(owner_token)
    server = client.post("/api/v1/servers", headers=headers, json={"name": "Media"}).json()
    channel = client.post(
        f"/api/v1/servers/{server['id']}/channels",
        headers=headers,
        json={"type": "voice", "name": "Launch audio"},
    ).json()
    invite = client.post(f"/api/v1/servers/{server['id']}/invites", headers=headers, json={}).json()
    joined = client.post(
        f"/api/v1/invites/{invite['code']}/join", headers=authorization(member_token)
    ).json()
    return server, channel, joined["member"]


def _direct_conversation(client: TestClient, first_token: str, second_token: str) -> str:
    second_id = client.get("/api/v1/users/me", headers=authorization(second_token)).json()["id"]
    request = client.post(
        "/api/v1/friends/requests",
        headers=authorization(first_token),
        json={"recipient_id": second_id},
    )
    assert request.status_code == 201
    accepted = client.post(
        f"/api/v1/friends/requests/{request.json()['id']}/accept",
        headers=authorization(second_token),
    )
    assert accepted.status_code == 200
    conversation = client.post(
        "/api/v1/direct-conversations",
        headers=authorization(first_token),
        json={"participant_id": second_id},
    )
    assert conversation.status_code == 201
    return str(conversation.json()["id"])


def _media_token(
    client: TestClient,
    access_token: str,
    resource_type: str,
    resource_id: str,
    sources: list[str],
) -> Any:
    return client.post(
        "/api/v1/media/token",
        headers=authorization(access_token),
        json={
            "resource_type": resource_type,
            "resource_id": resource_id,
            "publish_sources": sources,
        },
    )


def _signed_webhook(settings: Settings, payload: dict[str, Any]) -> tuple[str, dict[str, str]]:
    body = json.dumps(payload, separators=(",", ":"))
    digest = base64.b64encode(hashlib.sha256(body.encode()).digest()).decode()
    token = (
        api.AccessToken(settings.livekit_api_key, settings.livekit_api_secret.get_secret_value())
        .with_sha256(digest)
        .to_jwt()
    )
    return body, {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/webhook+json",
    }


def test_voice_token_enforces_membership_permission_and_channel_media_settings(
    media_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(media_client, "owner")
    member_token, _ = _account(media_client, "member")
    outsider_token, _ = _account(media_client, "outsider")
    server, channel, member = _voice_community(media_client, owner_token, member_token)

    issued = _media_token(
        media_client,
        member_token,
        "voice_channel",
        channel["id"],
        ["screen_share_audio", "camera", "microphone", "screen_share"],
    )
    assert issued.status_code == 201, issued.text
    payload = issued.json()
    assert payload["server_url"] == "ws://livekit:7880"
    assert payload["room_name"] == (
        f"oc_v1_vc_{server['id'].replace('-', '')}_{channel['id'].replace('-', '')}"
    )
    assert payload["publish_sources"] == [
        "microphone",
        "camera",
        "screen_share",
        "screen_share_audio",
    ]
    claims = api.TokenVerifier(
        integration_settings.livekit_api_key,
        integration_settings.livekit_api_secret.get_secret_value(),
    ).verify(payload["participant_token"])
    assert claims.video.room == payload["room_name"]
    assert claims.video.can_publish_sources == payload["publish_sources"]
    assert claims.video.can_publish_data is False
    assert claims.video.room_admin is None

    hidden = _media_token(media_client, outsider_token, "voice_channel", channel["id"], [])
    assert hidden.status_code == 404

    denied = media_client.put(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{member['id']}",
        headers=authorization(owner_token),
        json={"deny_permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert denied.status_code == 200
    hidden_member = _media_token(media_client, member_token, "voice_channel", channel["id"], [])
    assert hidden_member.status_code == 404

    denied = media_client.put(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{member['id']}",
        headers=authorization(owner_token),
        json={"deny_permissions": int(Permission.SPEAK)},
    )
    assert denied.status_code == 200
    assert (
        _media_token(
            media_client, member_token, "voice_channel", channel["id"], ["microphone"]
        ).status_code
        == 403
    )
    assert (
        _media_token(media_client, member_token, "voice_channel", channel["id"], []).status_code
        == 201
    )
    denied = media_client.put(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{member['id']}",
        headers=authorization(owner_token),
        json={"deny_permissions": int(Permission.STREAM)},
    )
    assert denied.status_code == 200
    stream_denied = _media_token(
        media_client, member_token, "voice_channel", channel["id"], ["screen_share"]
    )
    assert stream_denied.status_code == 403
    assert stream_denied.json()["error"]["code"] == "media_stream_denied"
    denied = media_client.put(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{member['id']}",
        headers=authorization(owner_token),
        json={"deny_permissions": int(Permission.SPEAK | Permission.CONNECT)},
    )
    assert denied.status_code == 200
    assert (
        _media_token(media_client, member_token, "voice_channel", channel["id"], []).status_code
        == 403
    )

    updated = media_client.patch(
        f"/api/v1/channels/{channel['id']}",
        headers=authorization(owner_token),
        json={"media_settings": {"video_enabled": False, "screen_share_enabled": False}},
    )
    assert updated.status_code == 200
    assert (
        _media_token(media_client, owner_token, "voice_channel", channel["id"], ["camera"]).json()[
            "error"
        ]["code"]
        == "media_camera_disabled"
    )
    assert (
        _media_token(
            media_client, owner_token, "voice_channel", channel["id"], ["screen_share"]
        ).json()["error"]["code"]
        == "media_screen_share_disabled"
    )


def test_direct_call_token_is_room_isolated_block_aware_and_session_bound(
    media_client: TestClient, integration_settings: Settings
) -> None:
    alice_token, alice_id = _account(media_client, "alice")
    bob_token, bob_id = _account(media_client, "bob")
    outsider_token, _ = _account(media_client, "outsider")
    conversation_id = _direct_conversation(media_client, alice_token, bob_token)

    issued = _media_token(
        media_client,
        alice_token,
        "direct_call",
        conversation_id,
        ["microphone", "camera", "screen_share", "screen_share_audio"],
    )
    assert issued.status_code == 201
    body = issued.json()
    assert body["room_name"] == f"oc_v1_dm_{conversation_id.replace('-', '')}"
    assert body["participant_identity"].startswith(f"oc_u_{alice_id.replace('-', '')}_s_")
    claims = api.TokenVerifier(
        integration_settings.livekit_api_key,
        integration_settings.livekit_api_secret.get_secret_value(),
    ).verify(body["participant_token"])
    assert claims.identity == body["participant_identity"]
    assert claims.attributes["orbitchat_user_id"] == alice_id
    assert claims.attributes["orbitchat_resource_id"] == conversation_id
    assert (
        _media_token(media_client, outsider_token, "direct_call", conversation_id, []).status_code
        == 404
    )
    assert (
        _media_token(media_client, alice_token, "voice_channel", conversation_id, []).status_code
        == 404
    )

    blocked = media_client.post(f"/api/v1/blocks/{bob_id}", headers=authorization(alice_token))
    assert blocked.status_code == 204
    blocked_call = _media_token(media_client, bob_token, "direct_call", conversation_id, [])
    assert blocked_call.status_code == 403
    assert blocked_call.json()["error"]["code"] == "relationship_blocked"

    blocked_body, blocked_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_blocked_direct_join",
            "createdAt": int(datetime.now(UTC).timestamp()),
            "room": {"name": body["room_name"]},
            "participant": {"identity": body["participant_identity"]},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit",
            content=blocked_body,
            headers=blocked_headers,
        ).status_code
        == 204
    )


def test_media_token_endpoint_is_authenticated_and_rate_limited(
    integration_settings: Settings,
) -> None:
    settings = integration_settings.model_copy(
        update={"media_token_rate_limit_attempts": 2, "media_token_rate_limit_window_seconds": 60}
    )
    with TestClient(create_app(settings)) as client:
        alice_token, _ = _account(client, "alice")
        bob_token, _ = _account(client, "bob")
        conversation_id = _direct_conversation(client, alice_token, bob_token)
        assert (
            client.post(
                "/api/v1/media/token",
                json={"resource_type": "direct_call", "resource_id": conversation_id},
            ).status_code
            == 401
        )
        assert (
            _media_token(client, alice_token, "direct_call", conversation_id, []).status_code == 201
        )
        assert (
            _media_token(client, alice_token, "direct_call", conversation_id, []).status_code == 201
        )
        limited = _media_token(client, alice_token, "direct_call", conversation_id, [])
        assert limited.status_code == 429
        assert int(limited.headers["Retry-After"]) >= 1


@pytest.mark.livekit
def test_real_livekit_server_accepts_authorized_scoped_token(
    media_client: TestClient, integration_settings: Settings
) -> None:
    alice_token, _ = _account(media_client, "alice")
    bob_token, _ = _account(media_client, "bob")
    conversation_id = _direct_conversation(media_client, alice_token, bob_token)
    issued = _media_token(media_client, alice_token, "direct_call", conversation_id, [])
    assert issued.status_code == 201
    validation_url = (
        f"{str(integration_settings.livekit_url).rstrip('/')}/rtc/validate?access_token="
        f"{quote(issued.json()['participant_token'])}"
    )
    with urlopen(validation_url, timeout=5) as response:
        assert response.status == 200
        assert response.read() == b"success"


async def test_livekit_webhooks_are_verified_idempotent_and_emit_call_state(
    media_client: TestClient, integration_settings: Settings
) -> None:
    alice_token, _ = _account(media_client, "alice")
    bob_token, _ = _account(media_client, "bob")
    conversation_id = _direct_conversation(media_client, alice_token, bob_token)
    issued = _media_token(media_client, alice_token, "direct_call", conversation_id, ["microphone"])
    assert issued.status_code == 201
    room_name = issued.json()["room_name"]
    identity = issued.json()["participant_identity"]
    now = int(datetime.now(UTC).timestamp())

    room_body, room_headers = _signed_webhook(
        integration_settings,
        {
            "event": "room_started",
            "id": "EV_room_started",
            "createdAt": now,
            "room": {"name": room_name},
        },
    )
    first = media_client.post(
        "/api/v1/media/webhooks/livekit", content=room_body, headers=room_headers
    )
    assert first.status_code == 204
    duplicate = media_client.post(
        "/api/v1/media/webhooks/livekit", content=room_body, headers=room_headers
    )
    assert duplicate.status_code == 204

    joined_body, joined_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_participant_joined",
            "createdAt": now,
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=joined_body, headers=joined_headers
        ).status_code
        == 204
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            participant = await session.scalar(
                select(MediaParticipant).where(MediaParticipant.participant_identity == identity)
            )
            assert participant is not None
            assert participant.state is MediaParticipantState.JOINED
            assert await session.scalar(select(func.count()).select_from(MediaWebhookEvent)) == 2
            events = list(
                (
                    await session.scalars(
                        select(OutboxEvent)
                        .where(OutboxEvent.event_type == "call.state_changed")
                        .order_by(OutboxEvent.recipient_user_id, OutboxEvent.sequence)
                    )
                ).all()
            )
            assert len(events) == 4
            assert {event.data["state"] for event in events} == {"started", "joined"}
    finally:
        await database.close()

    left_body, left_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_left",
            "id": "EV_participant_left",
            "createdAt": now + 1,
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=left_body, headers=left_headers
        ).status_code
        == 204
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            participant = await session.scalar(
                select(MediaParticipant).where(MediaParticipant.participant_identity == identity)
            )
            assert participant is not None
            assert participant.state is MediaParticipantState.LEFT
            assert participant.left_at is not None
    finally:
        await database.close()

    rejoined_body, rejoined_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_participant_rejoined",
            "createdAt": now + 2,
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=rejoined_body, headers=rejoined_headers
        ).status_code
        == 204
    )
    stale_body, stale_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_connection_aborted",
            "id": "EV_stale_aborted",
            "createdAt": now + 1,
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=stale_body, headers=stale_headers
        ).status_code
        == 204
    )
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            participant = await session.scalar(
                select(MediaParticipant).where(MediaParticipant.participant_identity == identity)
            )
            assert participant is not None
            assert participant.state is MediaParticipantState.JOINED
            assert participant.last_event_id == "EV_participant_rejoined"
    finally:
        await database.close()

    finished_body, finished_headers = _signed_webhook(
        integration_settings,
        {
            "event": "room_finished",
            "id": "EV_room_finished",
            "createdAt": now + 3,
            "room": {"name": room_name},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=finished_body, headers=finished_headers
        ).status_code
        == 204
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            participant = await session.scalar(
                select(MediaParticipant).where(MediaParticipant.participant_identity == identity)
            )
            assert participant is not None
            assert participant.state is MediaParticipantState.LEFT
            assert participant.left_at is not None
            call_events = list(
                (
                    await session.scalars(
                        select(OutboxEvent).where(OutboxEvent.event_type == "call.state_changed")
                    )
                ).all()
            )
            assert sum(event.data["state"] == "ended" for event in call_events) == 2
    finally:
        await database.close()


async def test_voice_webhook_rechecks_authorization_and_rejects_expired_grant(
    media_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(media_client, "owner")
    member_token, _ = _account(media_client, "member")
    _, channel, member = _voice_community(media_client, owner_token, member_token)
    issued = _media_token(
        media_client, member_token, "voice_channel", channel["id"], ["microphone"]
    )
    assert issued.status_code == 201
    room_name = issued.json()["room_name"]
    identity = issued.json()["participant_identity"]

    denied = media_client.put(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{member['id']}",
        headers=authorization(owner_token),
        json={"deny_permissions": int(Permission.CONNECT)},
    )
    assert denied.status_code == 200
    body, headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_denied_join",
            "createdAt": int(datetime.now(UTC).timestamp()),
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=body, headers=headers
        ).status_code
        == 204
    )
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            assert await session.scalar(select(func.count()).select_from(MediaParticipant)) == 0
            await session.execute(
                update(MediaRoomGrant).values(
                    issued_at=datetime.now(UTC) - timedelta(minutes=10),
                    expires_at=datetime.now(UTC) - timedelta(minutes=1),
                )
            )
            await session.commit()
    finally:
        await database.close()

    restored = media_client.delete(
        f"/api/v1/channels/{channel['id']}/permission-overrides/member/{member['id']}",
        headers=authorization(owner_token),
    )
    assert restored.status_code == 204
    expired_body, expired_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_expired_join",
            "createdAt": int(datetime.now(UTC).timestamp()),
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=expired_body, headers=expired_headers
        ).status_code
        == 204
    )
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            assert await session.scalar(select(func.count()).select_from(MediaParticipant)) == 0
    finally:
        await database.close()


async def test_voice_webhook_emits_membership_and_ignores_unbound_identities(
    media_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(media_client, "owner")
    member_token, member_id = _account(media_client, "member")
    server, channel, _ = _voice_community(media_client, owner_token, member_token)
    issued = _media_token(
        media_client, member_token, "voice_channel", channel["id"], ["microphone"]
    )
    assert issued.status_code == 201
    room_name = issued.json()["room_name"]
    identity = issued.json()["participant_identity"]
    now = int(datetime.now(UTC).timestamp())

    room_body, room_headers = _signed_webhook(
        integration_settings,
        {
            "event": "room_started",
            "id": "EV_voice_room_started",
            "createdAt": now,
            "room": {"name": room_name},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=room_body, headers=room_headers
        ).status_code
        == 204
    )

    joined_body, joined_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_voice_joined",
            "createdAt": now,
            "room": {"name": room_name},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=joined_body, headers=joined_headers
        ).status_code
        == 204
    )

    malformed_body, malformed_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_malformed_identity",
            "createdAt": now,
            "room": {"name": room_name},
            "participant": {"identity": "not-an-orbitchat-identity"},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=malformed_body, headers=malformed_headers
        ).status_code
        == 204
    )
    unbound_identity = f"oc_u_{uuid4().hex}_s_{uuid4().hex}"
    unbound_body, unbound_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_unbound_identity",
            "createdAt": now,
            "room": {"name": room_name},
            "participant": {"identity": unbound_identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=unbound_body, headers=unbound_headers
        ).status_code
        == 204
    )

    forged_room = f"oc_v1_vc_{uuid7().hex}_{channel['id'].replace('-', '')}"
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(update(MediaRoomGrant).values(room_name=forged_room))
            await session.commit()
    finally:
        await database.close()
    forged_body, forged_headers = _signed_webhook(
        integration_settings,
        {
            "event": "participant_joined",
            "id": "EV_forged_server_room",
            "createdAt": now,
            "room": {"name": forged_room},
            "participant": {"identity": identity},
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=forged_body, headers=forged_headers
        ).status_code
        == 204
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            participants = list((await session.scalars(select(MediaParticipant))).all())
            assert len(participants) == 1
            assert participants[0].user_id == UUID(member_id)
            voice_events = list(
                (
                    await session.scalars(
                        select(OutboxEvent).where(
                            OutboxEvent.event_type == "voice_channel.membership_changed"
                        )
                    )
                ).all()
            )
            assert len(voice_events) == 2
            assert {event.data["server_id"] for event in voice_events} == {server["id"]}
            assert {event.data["channel_id"] for event in voice_events} == {channel["id"]}
    finally:
        await database.close()


def test_webhook_rejects_bad_signature_content_type_encoding_and_size(
    media_client: TestClient, integration_settings: Settings
) -> None:
    payload = {
        "event": "room_started",
        "id": "EV_invalid_cases",
        "createdAt": int(datetime.now(UTC).timestamp()),
        "room": {"name": "foreign-room"},
    }
    body, headers = _signed_webhook(integration_settings, payload)
    bad_signature = media_client.post(
        "/api/v1/media/webhooks/livekit",
        content=body + " ",
        headers=headers,
    )
    assert bad_signature.status_code == 401
    assert bad_signature.json()["error"]["code"] == "invalid_livekit_webhook"
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit",
            content=body,
            headers={"Authorization": headers["Authorization"], "Content-Type": "application/json"},
        ).status_code
        == 415
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit",
            content=b"\xff",
            headers={"Content-Type": "application/webhook+json"},
        ).status_code
        == 400
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit",
            content=b"x" * 1025,
            headers={"Content-Type": "application/webhook+json"},
        ).status_code
        == 413
    )

    accepted_foreign = media_client.post(
        "/api/v1/media/webhooks/livekit", content=body, headers=headers
    )
    assert accepted_foreign.status_code == 204

    missing_id_body, missing_id_headers = _signed_webhook(
        integration_settings,
        {
            "event": "room_started",
            "createdAt": int(datetime.now(UTC).timestamp()),
            "room": {"name": "foreign-room"},
        },
    )
    missing_id = media_client.post(
        "/api/v1/media/webhooks/livekit", content=missing_id_body, headers=missing_id_headers
    )
    assert missing_id.status_code == 400
    assert missing_id.json()["error"]["code"] == "invalid_livekit_webhook"

    no_room_body, no_room_headers = _signed_webhook(
        integration_settings,
        {
            "event": "room_started",
            "id": "EV_no_room",
            "createdAt": int(datetime.now(UTC).timestamp()),
        },
    )
    assert (
        media_client.post(
            "/api/v1/media/webhooks/livekit", content=no_room_body, headers=no_room_headers
        ).status_code
        == 204
    )

    ungranted_room = f"oc_v1_dm_{uuid7().hex}"
    for event_id, event_type in (
        ("EV_ungranted_room", "room_started"),
        ("EV_missing_participant", "participant_joined"),
        ("EV_unhandled_event", "track_published"),
    ):
        ignored_body, ignored_headers = _signed_webhook(
            integration_settings,
            {
                "event": event_type,
                "id": event_id,
                "createdAt": int(datetime.now(UTC).timestamp()),
                "room": {"name": ungranted_room},
            },
        )
        assert (
            media_client.post(
                "/api/v1/media/webhooks/livekit",
                content=ignored_body,
                headers=ignored_headers,
            ).status_code
            == 204
        )


def test_decoder_capabilities_are_signed_without_expanding_media_grants(
    media_client: TestClient, integration_settings: Settings
) -> None:
    owner, _ = _account(media_client, "codecowner")
    member, _ = _account(media_client, "codecmember")
    _, channel, _ = _voice_community(media_client, owner, member)
    response = media_client.post(
        "/api/v1/media/token",
        headers=authorization(member),
        json={
            "resource_type": "voice_channel",
            "resource_id": channel["id"],
            "publish_sources": ["screen_share"],
            "video_receive_codecs": ["h264", "av1"],
        },
    )
    assert response.status_code == 201, response.text
    claims = api.TokenVerifier(
        integration_settings.livekit_api_key,
        integration_settings.livekit_api_secret.get_secret_value(),
    ).verify(response.json()["participant_token"])
    assert claims.attributes["orbitchat_video_receive_codecs"] == "h264,av1"
    assert claims.video.can_publish_sources == ["screen_share"]
    assert claims.video.can_publish_data is False
    assert claims.video.room_admin is None
