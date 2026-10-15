from __future__ import annotations

import base64
import hashlib
import json
from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock, MagicMock

import jwt
import pytest
from livekit import api
from pydantic import ValidationError
from redis.exceptions import RedisError

from orbitchat.adapters.livekit import (
    ALL_PUBLISH_SOURCES,
    LiveKitAdapter,
    LiveKitWebhookError,
    participant_publish_sources,
)
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import ChannelType, MediaResourceType
from orbitchat.media import service as media_service
from orbitchat.media.rooms import (
    ParsedMediaRoom,
    direct_call_room,
    parse_media_room,
    parse_participant_identity,
    participant_identity,
    voice_channel_room,
)
from orbitchat.media.schemas import MediaTokenRequest
from orbitchat.media.service import MediaService


def test_room_and_participant_names_are_deterministic_and_strict() -> None:
    server_id = uuid7()
    channel_id = uuid7()
    conversation_id = uuid7()
    user_id = uuid7()
    session_id = uuid7()

    voice = voice_channel_room(server_id, channel_id)
    assert voice == voice_channel_room(server_id, channel_id)
    assert parse_media_room(voice).server_id == server_id
    assert parse_media_room(voice).resource_id == channel_id
    direct = parse_media_room(direct_call_room(conversation_id))
    assert direct.resource_type is MediaResourceType.DIRECT_CALL
    assert direct.resource_id == conversation_id
    call_id = uuid7()
    generated = parse_media_room(direct_call_room(conversation_id, call_id))
    assert generated.call_id == call_id
    assert generated.resource_id == conversation_id
    assert direct.call_id is None
    identity = parse_participant_identity(participant_identity(user_id, session_id))
    assert identity.user_id == user_id
    assert identity.session_id == session_id

    for invalid in (
        "arbitrary-room",
        f"oc_v1_vc_{server_id.hex.upper()}_{channel_id.hex}",
        f"oc_v1_dm_{conversation_id.hex}extra",
    ):
        with pytest.raises(ValueError, match="invalid OrbitChat media room"):
            parse_media_room(invalid)
    with pytest.raises(ValueError, match="invalid OrbitChat participant identity"):
        parse_participant_identity(f"user_{user_id.hex}")
    with pytest.raises(ValueError, match="invalid OrbitChat participant identity"):
        parse_participant_identity(f"oc_u_{user_id.hex.upper()}_s_{session_id.hex}")


def test_media_request_rejects_duplicate_and_orphan_screen_audio() -> None:
    resource_id = uuid7()
    with pytest.raises(ValidationError, match="publish sources must be unique"):
        MediaTokenRequest(
            resource_type="voice_channel",
            resource_id=resource_id,
            publish_sources=["microphone", "microphone"],
        )
    with pytest.raises(ValidationError, match="screen_share_audio requires screen_share"):
        MediaTokenRequest(
            resource_type="direct_call",
            resource_id=resource_id,
            publish_sources=["screen_share_audio"],
        )

    request = MediaTokenRequest(resource_type="direct_call", resource_id=resource_id)
    assert request.publish_sources == []


def test_livekit_token_uses_short_room_exact_minimum_grants() -> None:
    settings = Settings(environment="test", livekit_token_ttl_seconds=120)
    adapter = LiveKitAdapter(settings)
    token = adapter.issue_participant_token(
        room_name="oc_v1_dm_019f5b20000070008000000000000020",
        participant_identity=(
            "oc_u_019f5b20000070008000000000000001_s_019f5b20000070008000000000000002"
        ),
        participant_name="Ada",
        publish_sources=["microphone", "camera"],
        attributes={"orbitchat_resource_type": "direct_call"},
    )
    claims = api.TokenVerifier(
        settings.livekit_api_key, settings.livekit_api_secret.get_secret_value()
    ).verify(token)
    assert claims.video.room_join is True
    assert claims.video.room == "oc_v1_dm_019f5b20000070008000000000000020"
    assert claims.video.can_publish is True
    assert claims.video.can_subscribe is True
    assert claims.video.can_publish_data is False
    assert claims.video.can_publish_sources == ["microphone", "camera"]
    assert claims.video.room_admin is None
    assert claims.video.room_create is None
    assert claims.video.room_list is None
    assert claims.attributes == {"orbitchat_resource_type": "direct_call"}
    raw_claims = jwt.decode(
        token,
        settings.livekit_api_secret.get_secret_value(),
        algorithms=["HS256"],
        issuer=settings.livekit_api_key,
    )
    assert 115 <= int(raw_claims["exp"]) - int(raw_claims["nbf"]) <= 120

    subscribe_only = adapter.issue_participant_token(
        room_name="oc_v1_dm_019f5b20000070008000000000000020",
        participant_identity="listen-only",
        participant_name="Listener",
        publish_sources=[],
        attributes={},
    )
    listen_claims = api.TokenVerifier(
        settings.livekit_api_key, settings.livekit_api_secret.get_secret_value()
    ).verify(subscribe_only)
    assert listen_claims.video.can_publish is False
    assert listen_claims.video.can_publish_sources == []
    assert listen_claims.video.can_publish_data is False


def test_livekit_webhook_verifies_signature_hash_and_bearer_prefix() -> None:
    settings = Settings(environment="test")
    adapter = LiveKitAdapter(settings)
    body = json.dumps(
        {
            "event": "room_started",
            "id": "EV_test",
            "createdAt": int(datetime.now(UTC).timestamp()),
            "room": {"name": "oc_v1_dm_019f5b20000070008000000000000020"},
        },
        separators=(",", ":"),
    )
    digest = base64.b64encode(hashlib.sha256(body.encode()).digest()).decode()
    signature = (
        api.AccessToken(settings.livekit_api_key, settings.livekit_api_secret.get_secret_value())
        .with_sha256(digest)
        .to_jwt()
    )
    event = adapter.receive_webhook(body, f"Bearer {signature}")
    assert event.id == "EV_test"
    assert event.event == "room_started"
    with pytest.raises(LiveKitWebhookError, match="verification failed"):
        adapter.receive_webhook(body + " ", signature)
    with pytest.raises(LiveKitWebhookError, match="authorization is missing"):
        adapter.receive_webhook(body, "")
    with pytest.raises(LiveKitWebhookError, match="authorization is missing"):
        adapter.receive_webhook(body, f"Basic {signature}")


def test_webhook_timestamp_falls_back_when_invalid() -> None:
    fallback = datetime.now(UTC)
    assert MediaService._event_time(0, fallback) is fallback
    assert MediaService._event_time(10**20, fallback) is fallback
    assert MediaService._event_time(1_700_000_000, fallback).year == 2023


@pytest.mark.asyncio
async def test_livekit_readiness_closes_client_on_success_and_failure(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    settings = Settings(environment="test")
    client = MagicMock()
    client.room.list_rooms = AsyncMock(return_value=api.ListRoomsResponse())
    client.aclose = AsyncMock()
    monkeypatch.setattr(api, "LiveKitAPI", MagicMock(return_value=client))

    await LiveKitAdapter(settings).ping()
    client.room.list_rooms.assert_awaited_once()
    client.aclose.assert_awaited_once()

    client.room.list_rooms.reset_mock(side_effect=True)
    client.room.list_rooms.side_effect = OSError("offline")
    client.aclose.reset_mock()
    with pytest.raises(ConnectionError, match="LiveKit server is unavailable"):
        await LiveKitAdapter(settings).ping()
    client.aclose.assert_awaited_once()


async def test_voice_event_recipients_require_bound_server_but_not_acting_identity(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    session = AsyncMock()
    service = MediaService(
        cast(Any, session), cast(Any, None), cast(Any, None), Settings(environment="test")
    )
    channel_id = uuid7()

    unbound = ParsedMediaRoom(MediaResourceType.VOICE_CHANNEL, channel_id, None)
    assert await service._authorized_recipients(unbound, None) == set()
    session.get.assert_not_awaited()

    server_id = uuid7()
    recipient_id = uuid7()
    session.get.return_value = SimpleNamespace(
        id=channel_id,
        server_id=server_id,
        type=ChannelType.VOICE,
    )
    recipients = AsyncMock(return_value={recipient_id})
    monkeypatch.setattr(media_service, "users_with_permission", recipients)

    room = ParsedMediaRoom(MediaResourceType.VOICE_CHANNEL, channel_id, server_id)
    assert await service._authorized_recipients(room, None) == {recipient_id}
    recipients.assert_awaited_once()


@pytest.mark.asyncio
async def test_media_rate_limit_fails_closed_when_redis_is_unavailable() -> None:
    redis = MagicMock()
    redis.rate_limit = AsyncMock(side_effect=RedisError("offline"))
    service = MediaService(MagicMock(), redis, MagicMock(), Settings(environment="test"))

    with pytest.raises(ApiError) as unavailable:
        await service._rate_limit(uuid7())
    assert unavailable.value.status_code == 503
    assert unavailable.value.code == "media_authorization_unavailable"

    redis.rate_limit = AsyncMock(return_value=(False, 0))
    with pytest.raises(ApiError) as limited:
        await service._rate_limit(uuid7())
    assert limited.value.status_code == 429
    assert limited.value.headers == {"Retry-After": "1"}


def test_native_receive_capabilities_are_optional_bounded_and_strict() -> None:
    base = {"resource_type": "direct_call", "resource_id": str(uuid7())}
    assert MediaTokenRequest.model_validate(base).video_receive_codecs is None
    empty = MediaTokenRequest.model_validate({**base, "video_receive_codecs": []})
    assert empty.video_receive_codecs == []
    assert MediaTokenRequest.model_validate(
        {**base, "video_receive_codecs": ["h264", "av1", "vp9"]}
    ).video_receive_codecs == ["h264", "av1", "vp9"]
    for invalid in (["h264", "h264"], ["amf"], ["h264"] * 6, "h264"):
        with pytest.raises(ValidationError):
            MediaTokenRequest.model_validate({**base, "video_receive_codecs": invalid})


@pytest.mark.parametrize(
    ("permission", "expected"),
    [
        (None, ALL_PUBLISH_SOURCES),
        ({}, frozenset()),
        ({"can_publish": False, "can_publish_sources": [api.TrackSource.CAMERA]}, frozenset()),
        ({"can_publish": True}, ALL_PUBLISH_SOURCES),
        (
            {"can_publish": True, "can_publish_sources": [api.TrackSource.MICROPHONE]},
            frozenset({"microphone"}),
        ),
        ({"can_publish": True, "can_publish_sources": [999]}, frozenset({"unknown:999"})),
        (
            {"can_publish": True, "can_publish_sources": [api.TrackSource.UNKNOWN]},
            frozenset({"unknown"}),
        ),
    ],
)
def test_participant_capabilities_preserve_missing_listener_and_unknown_states(
    permission: dict[str, Any] | None,
    expected: frozenset[str],
) -> None:
    participant = api.ParticipantInfo(identity="synthetic")
    if permission is not None:
        participant.permission.CopyFrom(api.ParticipantPermission(**permission))
    assert participant_publish_sources(participant) == expected
