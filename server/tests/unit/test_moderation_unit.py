from __future__ import annotations

import asyncio
from datetime import UTC, datetime, timedelta
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock, MagicMock
from uuid import uuid4

import pytest
from fastapi.testclient import TestClient
from livekit import api

from orbitchat.adapters.livekit import LiveKitAdapter, LiveParticipant
from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import (
    ALL_PERMISSIONS,
    Channel,
    ChannelPermissionOverride,
    ChannelType,
    CommunityServer,
    OverrideTargetType,
    Permission,
    ServerMember,
)
from orbitchat.moderation.evictions import VoiceEvictionWorker, attempt_after_commit
from orbitchat.moderation.schemas import REASON_MAX_LENGTH, validated_reason
from orbitchat.permissions.service import (
    PermissionContext,
    active_timeout,
    channel_permissions,
    restrict_timed_out,
)
from orbitchat.resources import ApplicationResources


def test_reason_is_normalized_and_rejects_hidden_characters() -> None:
    assert validated_reason(None) is None
    assert validated_reason("   ") is None
    assert validated_reason("  spam   and  flood ") == "spam and flood"
    assert validated_reason("team 👩\u200d💻 raid") == "team 👩\u200d💻 raid"
    assert validated_reason("x" * REASON_MAX_LENGTH) == "x" * REASON_MAX_LENGTH
    for invalid in (
        "null\u0000byte",
        "bell\u0007",
        "rtl\u202eoverride",
        "iso\u2066late",
        "spam\nreason",
        "spam\treason",
    ):
        with pytest.raises(ValueError, match="control characters"):
            validated_reason(invalid)
    with pytest.raises(ValueError, match="at most"):
        validated_reason("x" * (REASON_MAX_LENGTH + 1))


def _member(timeout_until: datetime | None, user_id: Any = None) -> ServerMember:
    return ServerMember(
        id=uuid4(), server_id=uuid4(), user_id=user_id or uuid4(), timeout_until=timeout_until
    )


def test_timeout_boundary_uses_server_time_and_exempts_owner() -> None:
    now = datetime(2026, 9, 28, 12, tzinfo=UTC)
    owner_id = uuid4()
    assert active_timeout(_member(None), owner_id, now) is None
    assert active_timeout(_member(now), owner_id, now) is None
    later = now + timedelta(microseconds=1)
    assert active_timeout(_member(later), owner_id, now) == later
    assert active_timeout(_member(later, owner_id), owner_id, now) is None
    assert active_timeout(_member(now - timedelta(days=1)), owner_id) is None
    assert restrict_timed_out(ALL_PERMISSIONS, later) == int(Permission.VIEW_CHANNEL)
    assert restrict_timed_out(ALL_PERMISSIONS, None) == ALL_PERMISSIONS


def test_channel_overrides_cannot_regrant_actions_during_timeout() -> None:
    server = CommunityServer(id=uuid4(), owner_id=uuid4(), name="Server")
    member = _member(None)
    everyone_id = uuid4()
    until = datetime.now(UTC) + timedelta(minutes=5)
    channel = Channel(
        id=uuid4(), server_id=server.id, type=ChannelType.TEXT, name="chat", is_private=False
    )
    override = ChannelPermissionOverride(
        channel_id=channel.id,
        target_type=OverrideTargetType.MEMBER,
        target_id=member.id,
        allow_permissions=int(Permission.SEND_MESSAGES | Permission.MANAGE_MESSAGES),
        deny_permissions=0,
    )
    base = int(Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES)
    context = PermissionContext(
        server=server,
        member=member,
        permissions=restrict_timed_out(base, until),
        highest_role_position=0,
        role_ids=frozenset({everyone_id}),
        everyone_role_id=everyone_id,
        timeout_until=until,
        base_permissions=base,
    )
    assert channel_permissions(context, channel, [override]) == int(Permission.VIEW_CHANNEL)
    administrator = PermissionContext(
        server=server,
        member=member,
        permissions=restrict_timed_out(ALL_PERMISSIONS, until),
        highest_role_position=0,
        role_ids=frozenset({everyone_id}),
        everyone_role_id=everyone_id,
        timeout_until=until,
        base_permissions=ALL_PERMISSIONS,
    )
    assert channel_permissions(administrator, channel, []) == int(Permission.VIEW_CHANNEL)


async def test_voice_eviction_is_skipped_without_media_adapter() -> None:
    session = cast(Any, object())
    assert await attempt_after_commit(session, None, [uuid4()]) is None
    assert await attempt_after_commit(session, cast(Any, object()), []) is None


async def test_immediate_eviction_failure_is_left_for_the_worker() -> None:
    class BrokenSession:
        rolled_back = False

        async def scalars(self, *_: object, **__: object) -> None:
            raise RuntimeError("database unavailable")

        async def rollback(self) -> None:
            self.rolled_back = True

    session = BrokenSession()
    await attempt_after_commit(cast(Any, session), cast(Any, object()), [uuid4()])
    assert session.rolled_back is True


async def test_eviction_worker_survives_iteration_failures_and_stops() -> None:
    worker = VoiceEvictionWorker(cast(Any, None), cast(Any, None), poll_seconds=0.5)
    calls = 0

    async def run_once() -> int:
        nonlocal calls
        calls += 1
        if calls == 1:
            raise RuntimeError("transient")
        worker._stop.set()  # pyright: ignore[reportPrivateUsage]
        return 0

    worker.run_once = run_once  # type: ignore[method-assign]
    await worker.start()
    task = worker._task  # pyright: ignore[reportPrivateUsage]
    await worker.start()
    assert task is not None and worker._task is task  # pyright: ignore[reportPrivateUsage]
    await asyncio.wait_for(task, timeout=5)
    await worker.close()
    assert calls == 2


async def test_livekit_removal_treats_missing_participants_as_done(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    client = MagicMock()
    client.aclose = AsyncMock()
    client.room.remove_participant = AsyncMock(
        side_effect=[
            None,
            api.TwirpError("not_found", "participant not found", status=404),
            api.TwirpError("unavailable", "try later", status=503),
        ]
    )
    monkeypatch.setattr(api, "LiveKitAPI", MagicMock(return_value=client))
    adapter = LiveKitAdapter(Settings(environment="test"))
    await adapter.remove_participant(room_name="room", participant_identity="identity")
    await adapter.remove_participant(room_name="room", participant_identity="identity")
    with pytest.raises(api.TwirpError):
        await adapter.remove_participant(room_name="room", participant_identity="identity")
    assert client.aclose.await_count == 3


async def test_livekit_lists_participants_of_prefixed_rooms_only(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    client = MagicMock()
    client.aclose = AsyncMock()
    client.room.list_rooms = AsyncMock(
        return_value=api.ListRoomsResponse(
            rooms=[
                api.Room(name="oc_v1_vc_a"),
                api.Room(name="oc_v1_dm_b"),
                api.Room(name="oc_v1_vc_c"),
            ]
        )
    )
    client.room.list_participants = AsyncMock(
        side_effect=[
            api.ListParticipantsResponse(
                participants=[
                    api.ParticipantInfo(
                        identity="one",
                        permission=api.ParticipantPermission(
                            can_publish=True, can_publish_sources=[api.TrackSource.MICROPHONE]
                        ),
                    ),
                    api.ParticipantInfo(
                        identity="two", permission=api.ParticipantPermission(can_publish=False)
                    ),
                ]
            ),
            api.TwirpError("not_found", "room closed", status=404),
        ]
    )
    monkeypatch.setattr(api, "LiveKitAPI", MagicMock(return_value=client))
    adapter = LiveKitAdapter(Settings(environment="test"))
    assert await adapter.list_room_participants(room_prefix="oc_v1_vc_") == [
        LiveParticipant("oc_v1_vc_a", "one", frozenset({"microphone"})),
        LiveParticipant("oc_v1_vc_a", "two", frozenset()),
    ]
    assert [call.args[0].room for call in client.room.list_participants.await_args_list] == [
        "oc_v1_vc_a",
        "oc_v1_vc_c",
    ]
    client.room.list_participants = AsyncMock(
        side_effect=api.TwirpError("unavailable", "try later", status=503)
    )
    with pytest.raises(api.TwirpError):
        await adapter.list_room_participants(room_prefix="oc_v1_vc_")
    assert client.aclose.await_count == 2


async def test_eviction_worker_reconciles_on_its_own_interval() -> None:
    worker = VoiceEvictionWorker(
        cast(Any, None), cast(Any, None), poll_seconds=0.5, reconcile_seconds=60
    )
    reconciles = runs = 0

    async def reconcile_once() -> int:
        nonlocal reconciles
        reconciles += 1
        raise RuntimeError("LiveKit unavailable")

    async def run_once() -> int:
        nonlocal runs
        runs += 1
        if runs == 2:
            worker._stop.set()  # pyright: ignore[reportPrivateUsage]
        return 0

    worker.reconcile_once = reconcile_once  # type: ignore[method-assign]
    worker.run_once = run_once  # type: ignore[method-assign]
    worker.poll_seconds = 0.01
    await worker.start()
    task = worker._task  # pyright: ignore[reportPrivateUsage]
    assert task is not None
    await asyncio.wait_for(task, timeout=5)
    await worker.close()
    # A failing reconciliation does not stop retries, and it waits for its own interval.
    assert (reconciles, runs) == (1, 2)


async def test_voice_eviction_worker_starts_without_realtime_publisher(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    started: list[str] = []

    class Recorder:
        def __init__(self, name: str) -> None:
            self.name = name

        async def start(self) -> None:
            started.append(self.name)

    resources = cast(
        ApplicationResources,
        SimpleNamespace(
            outbox_publisher=Recorder("outbox"),
            voice_evictions=Recorder("voice"),
            multipart_worker=Recorder("multipart"),
        ),
    )
    await ApplicationResources.start(resources, realtime=False, voice_evictions=True)
    assert started == ["multipart", "voice"]
    await ApplicationResources.start(resources, realtime=True, voice_evictions=False)
    assert started == ["multipart", "voice", "multipart", "outbox"]

    calls: list[dict[str, bool]] = []

    class FakeResources:
        async def start(self, **flags: bool) -> None:
            calls.append(flags)

        async def close(self) -> None:
            return None

    monkeypatch.setattr(
        ApplicationResources, "create", classmethod(lambda _cls, _s, _metrics=None: FakeResources())
    )
    settings = Settings(environment="test", realtime_publisher_enabled=False)
    with TestClient(create_app(settings)):
        pass
    assert calls == [{"realtime": False, "voice_evictions": True}]
