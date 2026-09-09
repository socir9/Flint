from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from urllib.parse import quote
from uuid import uuid4

import pytest
from fastapi.testclient import TestClient

from tests.helpers import authorization
from tests.integration.test_messages_api import _account, _community_with_member, _message
from tests.integration.test_realtime import _open_and_replay, _receive_type

pytestmark = pytest.mark.integration
pytest_plugins = ("tests.integration.test_realtime",)


def test_reaction_concurrency_pagination_permissions_and_deleted_message(
    api_client: TestClient,
) -> None:
    a, aid = _account(api_client, "reaction_a")
    b, bid = _account(api_client, "reaction_b")
    stranger, _ = _account(api_client, "reaction_stranger")
    _, channel, _ = _community_with_member(api_client, a, b)
    original = _message(api_client, channel, a, "React here", "reaction-origin").json()
    base = f"/api/v1/messages/{original['id']}"

    def add() -> int:
        return api_client.post(
            base + "/reactions", headers=authorization(a), json={"emoji": "👍"}
        ).status_code

    with ThreadPoolExecutor(max_workers=4) as pool:
        assert list(pool.map(lambda _: add(), range(4))) == [201] * 4
    snapshot = api_client.get(base, headers=authorization(a)).json()
    assert len(snapshot["reactions"]) == 1
    assert snapshot["reactions_revision"] == 1
    assert (
        api_client.post(
            base + "/reactions", headers=authorization(b), json={"emoji": "👍"}
        ).status_code
        == 201
    )
    users = base + f"/reactions/{quote('👍')}/users"
    first = api_client.get(users, headers=authorization(a), params={"limit": 1}).json()
    assert len(first["items"]) == 1 and first["next_cursor"]
    second = api_client.get(
        users, headers=authorization(a), params={"limit": 1, "cursor": first["next_cursor"]}
    ).json()
    assert {first["items"][0]["user_id"], second["items"][0]["user_id"]} == {aid, bid}
    assert first["items"][0]["user"]["display_name"]
    assert second["next_cursor"] is None
    assert api_client.post(f"/api/v1/blocks/{bid}", headers=authorization(a)).status_code == 204
    hidden = api_client.get(users, headers=authorization(a)).json()
    assert next(item for item in hidden["items"] if item["user_id"] == bid)["user"] is None
    assert api_client.delete(f"/api/v1/blocks/{bid}", headers=authorization(a)).status_code == 204
    assert api_client.get(users, headers=authorization(a), params={"limit": 51}).status_code == 422
    denied_users = api_client.get(users, headers=authorization(stranger))
    assert denied_users.status_code == 404
    absent_users = api_client.get(
        f"/api/v1/messages/{uuid4()}/reactions/{quote('👍')}/users", headers=authorization(stranger)
    )
    assert (
        denied_users.json()["error"]["code"]
        == absent_users.json()["error"]["code"]
        == "message_not_found"
    )
    assert (
        api_client.post(
            base + "/reactions", headers=authorization(stranger), json={"emoji": "👍"}
        ).status_code
        == 404
    )
    for emoji in ["", "x", "<img src=x>", "👍👍", "a" * 65, "\\ud800"]:
        assert (
            api_client.post(
                base + "/reactions", headers=authorization(a), json={"emoji": emoji}
            ).status_code
            == 422
        )
    assert (
        api_client.delete(base + f"/reactions/{quote('👍')}", headers=authorization(a)).status_code
        == 204
    )
    remaining = api_client.get(base, headers=authorization(b)).json()
    assert remaining["reactions_revision"] == 3
    assert [r["user_id"] for r in remaining["reactions"]] == [bid]
    assert api_client.delete(base, headers=authorization(a)).status_code == 204
    assert api_client.get(users, headers=authorization(a)).status_code == 404
    assert (
        api_client.post(
            base + "/reactions", headers=authorization(a), json={"emoji": "👍"}
        ).status_code
        == 404
    )
    assert (
        api_client.delete(base + f"/reactions/{quote('👍')}", headers=authorization(b)).status_code
        == 404
    )


def test_reply_preview_is_persisted_batched_and_unavailable_after_delete(
    api_client: TestClient,
) -> None:
    a, aid = _account(api_client, "reply_a")
    b, _ = _account(api_client, "reply_b")
    _, channel, _ = _community_with_member(api_client, a, b)
    original = _message(
        api_client, channel, a, "<script>safe text</script>" + "z" * 300, "reply-origin"
    ).json()
    replies = [
        _message(
            api_client, channel, b, f"reply {i}", f"reply-{i}", reply_to_id=original["id"]
        ).json()
        for i in range(3)
    ]
    for reply in replies:
        assert reply["reply_to_id"] == original["id"]
        assert reply["reply"]["author_id"] == aid
        assert reply["reply"]["excerpt"].startswith("<script>")
        assert len(reply["reply"]["excerpt"]) == 160
    history = api_client.get(
        f"/api/v1/channels/{channel}/messages", headers=authorization(b)
    ).json()
    assert all(item["reply"]["author_id"] == aid for item in history["items"] if item["reply"])
    api_client.delete(f"/api/v1/messages/{original['id']}", headers=authorization(a))
    loaded = api_client.get(f"/api/v1/messages/{replies[0]['id']}", headers=authorization(b)).json()
    assert loaded["reply"]["unavailable"] is True
    assert loaded["reply"]["excerpt"] == ""
    assert loaded["reply"]["author_id"] is None


def test_two_identities_reactions_reply_and_reconnect(realtime_client: TestClient) -> None:
    client = realtime_client
    a, aid = _account(client, "live_reaction_a")
    b, bid = _account(client, "live_reaction_b")
    _, channel, _ = _community_with_member(client, a, b)
    ma, wa, _ = _open_and_replay(client, a)
    mb, wb, _ = _open_and_replay(client, b)
    try:
        original = _message(client, channel, a, "Live origin", "live-origin").json()
        _receive_type(wa, "message.created")
        assert _receive_type(wb, "message.created")["data"]["message"]["id"] == original["id"]
        base = f"/api/v1/messages/{original['id']}/reactions"
        client.post(base, headers=authorization(a), json={"emoji": "👍"})
        _receive_type(wa, "reaction.added")
        assert _receive_type(wb, "reaction.added")["data"]["message"]["reactions_revision"] == 1
        client.post(base, headers=authorization(b), json={"emoji": "👍"})
        event = _receive_type(wa, "reaction.added")
        assert {r["user_id"] for r in event["data"]["message"]["reactions"]} == {aid, bid}
        last_b = _receive_type(wb, "reaction.added")["sequence"]
        mb.__exit__(None, None, None)
        mb = None
        client.delete(base + "/" + quote("👍"), headers=authorization(a))
        removed = _receive_type(wa, "reaction.removed")
        assert [r["user_id"] for r in removed["data"]["message"]["reactions"]] == [bid]
        reply = _message(
            client, channel, a, "Live reply", "live-reply", reply_to_id=original["id"]
        ).json()
        assert (
            _receive_type(wa, "message.created")["data"]["message"]["reply"]["excerpt"]
            == "Live origin"
        )
        with client.websocket_connect(
            f"/api/v1/realtime?after={last_b}", headers=authorization(b)
        ) as resumed:
            assert resumed.receive_json()["type"] == "connection.ready"
            replayed = _receive_type(resumed, "reaction.removed")
            assert replayed["data"]["message"]["reactions_revision"] == 3
            assert _receive_type(resumed, "message.created")["data"]["message"]["id"] == reply["id"]
        final = client.get(f"/api/v1/messages/{original['id']}", headers=authorization(b)).json()
        assert final["reactions_revision"] == 3
    finally:
        ma.__exit__(None, None, None)
        if mb is not None:
            mb.__exit__(None, None, None)
