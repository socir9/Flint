"""Issue 167: call lifecycle isolation and least-privilege voice grants."""

from datetime import UTC, datetime
from uuid import uuid4

import pytest
from fastapi.testclient import TestClient

from orbitchat.config import Settings
from orbitchat.db.models import Permission
from tests.helpers import authorization
from tests.integration.test_media_api import (
    _account,
    _direct_conversation,
    _media_token,
    _signed_webhook,
    _voice_community,
)

pytestmark = pytest.mark.integration


def test_issue167_voice_and_listener_do_not_need_camera_or_stream(api_client: TestClient):
    owner, _ = _account(api_client, "audit_voice_owner")
    member, _ = _account(api_client, "audit_voice_member")
    _, channel, membership = _voice_community(api_client, owner, member)
    path = f"/api/v1/channels/{channel['id']}"
    assert (
        api_client.patch(
            path,
            headers=authorization(owner),
            json={
                "media_settings": {"video_enabled": False, "screen_share_enabled": False},
            },
        ).status_code
        == 200
    )
    assert (
        _media_token(api_client, member, "voice_channel", channel["id"], ["microphone"]).status_code
        == 201
    )
    assert (
        _media_token(api_client, member, "voice_channel", channel["id"], ["camera"]).status_code
        == 403
    )
    assert (
        _media_token(
            api_client, member, "voice_channel", channel["id"], ["screen_share"]
        ).status_code
        == 403
    )
    assert (
        api_client.put(
            path + f"/permission-overrides/member/{membership['id']}",
            headers=authorization(owner),
            json={"deny_permissions": int(Permission.SPEAK | Permission.STREAM)},
        ).status_code
        == 200
    )
    listener = _media_token(api_client, member, "voice_channel", channel["id"], [])
    assert listener.status_code == 201
    assert listener.json()["publish_sources"] == []
    assert (
        _media_token(api_client, member, "voice_channel", channel["id"], ["microphone"]).status_code
        == 403
    )


def test_issue167_finished_room_ends_only_its_call_generation(
    api_client: TestClient, integration_settings: Settings
):
    alice, _ = _account(api_client, "audit_finish_alice")
    bob, _ = _account(api_client, "audit_finish_bob")
    conversation = _direct_conversation(api_client, alice, bob)
    path = f"/api/v1/media/direct-calls/{conversation}"

    def action(token, verb, call_id):
        response = api_client.post(
            path, headers=authorization(token), json={"action": verb, "call_id": call_id}
        )
        assert response.status_code == 200, response.text

    def finished(room, event_id):
        body, headers = _signed_webhook(
            integration_settings,
            {
                "id": event_id,
                "event": "room_finished",
                "createdAt": int(datetime.now(UTC).timestamp()),
                "room": {"name": room},
            },
        )
        response = api_client.post("/api/v1/media/webhooks/livekit", content=body, headers=headers)
        assert response.status_code in (200, 204), response.text

    first = str(uuid4())
    action(alice, "start", first)
    action(bob, "accept", first)
    token = _media_token(api_client, alice, "direct_call", conversation, ["microphone"])
    assert token.status_code == 201
    old_room = token.json()["room_name"]
    assert old_room.endswith(first.replace("-", ""))
    finished(old_room, "EV_issue167_first_finished")
    calls = api_client.get("/api/v1/media/direct-calls", headers=authorization(bob)).json()["items"]
    assert calls[0]["state"] == "ended"
    second = str(uuid4())
    action(alice, "start", second)
    action(bob, "accept", second)
    new_token = _media_token(api_client, bob, "direct_call", conversation, ["microphone"])
    assert new_token.status_code == 201
    assert new_token.json()["room_name"] != old_room
    # Both replay of the same event and a separately delivered old-room finish
    # must leave the new invitation untouched, even with a current timestamp.
    finished(old_room, "EV_issue167_first_finished")
    finished(old_room, "EV_issue167_delayed_finished")
    calls = api_client.get("/api/v1/media/direct-calls", headers=authorization(bob)).json()["items"]
    assert (calls[0]["call_id"], calls[0]["state"]) == (second, "accepted")
    finished(new_token.json()["room_name"], "EV_issue167_second_finished")
    action(alice, "start", str(uuid4()))
