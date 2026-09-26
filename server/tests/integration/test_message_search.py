from __future__ import annotations

from datetime import UTC, datetime, timedelta, timezone
from typing import Any
from uuid import uuid4

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import text, update

from orbitchat.config import Settings
from orbitchat.db.models import Message, Permission
from orbitchat.db.session import Database
from orbitchat.messages.search import excerpt
from tests.helpers import authorization
from tests.integration.test_media_api import _direct_conversation
from tests.integration.test_messages_api import _account, _community_with_member, _message

pytestmark = pytest.mark.integration
SEARCH = "/api/v1/messages/search"


def _dm(
    client: TestClient, conversation_id: str, token: str, content: str, key: str
) -> dict[str, Any]:
    response = client.post(
        f"/api/v1/direct-conversations/{conversation_id}/messages",
        headers={**authorization(token), "Idempotency-Key": key},
        json={"content": content},
    )
    assert response.status_code == 201, response.text
    return response.json()


def _search(client: TestClient, token: str, **params: object):
    return client.get(SEARCH, headers=authorization(token), params=params)


def test_text_search_is_permission_scoped_and_describes_results(api_client: TestClient) -> None:
    a, aid = _account(api_client, "search_a")
    b, _ = _account(api_client, "search_b")
    c, _ = _account(api_client, "search_c")
    server_id, general, member_b = _community_with_member(api_client, a, b)
    secret = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=authorization(a),
        json={"type": "text", "name": "secret", "is_private": True},
    ).json()["id"]
    hidden = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=authorization(a),
        json={"type": "text", "name": "hidden"},
    ).json()["id"]
    assert (
        api_client.put(
            f"/api/v1/channels/{hidden}/permission-overrides/member/{member_b}",
            headers=authorization(a),
            json={"deny_permissions": int(Permission.VIEW_CHANNEL)},
        ).status_code
        == 200
    )
    other_server, other_channel, _ = _community_with_member(api_client, c, a)
    ab = _direct_conversation(api_client, a, b)
    ac = _direct_conversation(api_client, a, c)

    visible = _message(api_client, general, a, "Find the Needle in general", "g1").json()
    _message(api_client, general, a, "unrelated chatter", "g2")
    _message(api_client, secret, a, "needle in the private channel", "s1")
    _message(api_client, hidden, a, "needle in a denied channel", "h1")
    _message(api_client, other_channel, c, "needle in another server", "o1")
    direct = _dm(api_client, ab, a, "a needle for b", "d1")
    _dm(api_client, ac, a, "a needle for c", "d2")
    deleted = _message(api_client, general, a, "deleted needle", "g3").json()
    assert (
        api_client.delete(f"/api/v1/messages/{deleted['id']}", headers=authorization(a)).status_code
        == 204
    )

    response = _search(api_client, b, q="  NEEDLE ")
    assert response.status_code == 200, response.text
    items = response.json()["items"]
    assert [item["message_id"] for item in items] == [direct["id"], visible["id"]]
    dm_result, channel_result = items
    assert dm_result["direct_conversation_id"] == ab
    assert dm_result["channel_id"] is None and dm_result["server_id"] is None
    assert dm_result["scope_name"] == "Search_A"
    assert channel_result["channel_id"] == general
    assert channel_result["server_id"] == server_id
    assert channel_result["server_name"] == "Messages"
    assert channel_result["scope_name"] == "general"
    assert channel_result["author_id"] == aid
    assert channel_result["author"]["username"] == "search_a"
    assert channel_result["excerpt"] == "Find the Needle in general"
    assert channel_result["created_at"] == visible["created_at"]
    assert response.json()["next_cursor"] is None

    owner_view = {item["scope_name"] for item in _search(api_client, a, q="needle").json()["items"]}
    assert owner_view == {"general", "secret", "hidden", "Search_B", "Search_C"}
    assert {item["server_id"] for item in _search(api_client, c, q="needle").json()["items"]} == {
        other_server,
        None,
    }

    assert _search(api_client, b, channel_id=secret).status_code == 404
    assert _search(api_client, b, channel_id=hidden, q="needle").status_code == 404
    assert _search(api_client, b, channel_id=other_channel).status_code == 404
    denied_dm = _search(api_client, b, conversation_id=ac)
    assert denied_dm.status_code == 404
    assert denied_dm.json()["error"]["code"] == "conversation_not_found"
    assert api_client.get(SEARCH, params={"q": "needle"}).status_code == 401
    assert _search(api_client, b).json()["error"]["code"] == "search_filter_required"
    assert _search(api_client, b, q="n").json()["error"]["code"] == "search_query_too_short"
    assert _search(api_client, b, q="x" * 201).status_code == 422
    conflict = _search(api_client, b, channel_id=general, conversation_id=ab)
    assert conflict.json()["error"]["code"] == "search_scope_conflict"


def test_like_wildcards_are_literal_and_excerpt_is_bounded(api_client: TestClient) -> None:
    a, _ = _account(api_client, "literal_a")
    b, _ = _account(api_client, "literal_b")
    _, general, _ = _community_with_member(api_client, a, b)
    _message(api_client, general, a, "discount 100% today", "l1")
    _message(api_client, general, a, "discount 1000 today", "l2")
    _message(api_client, general, a, "file_name here", "l3")
    _message(api_client, general, a, "filexname here", "l4")
    long_text = "a" * 500 + " target phrase " + "b" * 500
    _message(api_client, general, a, long_text, "l5")
    assert [i["excerpt"] for i in _search(api_client, b, q="100%").json()["items"]] == [
        "discount 100% today"
    ]
    assert [i["excerpt"] for i in _search(api_client, b, q="file_").json()["items"]] == [
        "file_name here"
    ]
    long_excerpt = _search(api_client, b, q="TARGET phrase").json()["items"][0]["excerpt"]
    assert "target phrase" in long_excerpt
    assert len(long_excerpt) <= 200
    assert long_excerpt.startswith("…") and long_excerpt.endswith("…")
    assert excerpt(None, "x") == "Attachment"
    assert excerpt("short", None) == "short"


def test_author_and_scope_filters_combine_with_text_and_paginate(api_client: TestClient) -> None:
    a, aid = _account(api_client, "author_a")
    b, bid = _account(api_client, "author_b")
    server_id, general, _ = _community_with_member(api_client, a, b)
    random = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=authorization(a),
        json={"type": "text", "name": "random"},
    ).json()["id"]
    ab = _direct_conversation(api_client, a, b)
    expected: list[str] = []
    for index in range(5):
        expected.append(
            _message(api_client, general, b, f"report {index}", f"b{index}").json()["id"]
        )
    _message(api_client, general, a, "report from a", "a1")
    _message(api_client, random, b, "report in random", "r1")
    _dm(api_client, ab, b, "report in dm", "dm1")

    by_author = _search(api_client, a, author_id=bid).json()["items"]
    assert {item["author_id"] for item in by_author} == {bid}
    assert len(by_author) == 7
    combined = _search(api_client, a, q="report", author_id=bid, channel_id=general, limit=2)
    first = combined.json()
    assert [item["message_id"] for item in first["items"]] == expected[::-1][:2]
    assert first["next_cursor"]
    pages = [*first["items"]]
    cursor = first["next_cursor"]
    while cursor:
        page = _search(
            api_client, a, q="report", author_id=bid, channel_id=general, limit=2, cursor=cursor
        ).json()
        pages.extend(page["items"])
        cursor = page["next_cursor"]
    assert [item["message_id"] for item in pages] == expected[::-1]
    reused = _search(
        api_client, a, q="other", author_id=bid, channel_id=general, cursor=first["next_cursor"]
    )
    assert reused.status_code == 400
    assert reused.json()["error"]["code"] == "invalid_cursor"
    assert (
        _search(api_client, a, q="report", author_id=aid, channel_id=random).json()["items"] == []
    )
    dm_only = _search(api_client, a, q="report", conversation_id=ab).json()["items"]
    assert [item["excerpt"] for item in dm_only] == ["report in dm"]
    assert dm_only[0]["author"]["username"] == "author_b"
    assert api_client.post(f"/api/v1/blocks/{bid}", headers=authorization(a)).status_code == 204
    blocked = _search(api_client, a, q="report in dm").json()["items"]
    assert blocked[0]["author_id"] == bid and blocked[0]["author"] is None


async def test_date_range_boundaries_and_explicit_time_zones(
    api_client: TestClient, integration_settings: Settings
) -> None:
    a, _ = _account(api_client, "date_a")
    b, _ = _account(api_client, "date_b")
    _, general, _ = _community_with_member(api_client, a, b)
    base = datetime(2026, 3, 29, 0, 30, tzinfo=UTC)
    ids = [_message(api_client, general, a, f"dated {i}", f"t{i}").json()["id"] for i in range(4)]
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            for index, message_id in enumerate(ids):
                await session.execute(
                    update(Message)
                    .where(Message.id == message_id)
                    .values(created_at=base + timedelta(hours=index))
                )
            await session.commit()
    finally:
        await database.close()

    def found(**params: object) -> list[str]:
        response = _search(api_client, b, q="dated", **params)
        assert response.status_code == 200, response.text
        return [item["excerpt"] for item in response.json()["items"]]

    after = base + timedelta(hours=1)
    before = base + timedelta(hours=3)
    assert found(after=after.isoformat(), before=before.isoformat()) == ["dated 2", "dated 1"]
    plus_two = timezone(timedelta(hours=2))
    assert found(
        after=after.astimezone(plus_two).isoformat(), before=before.astimezone(plus_two).isoformat()
    ) == ["dated 2", "dated 1"]
    assert found(after=(after + timedelta(microseconds=1)).isoformat()) == ["dated 3", "dated 2"]
    assert found(before=(base + timedelta(microseconds=1)).isoformat()) == ["dated 0"]
    assert found(before=base.isoformat()) == []
    only_date = _search(api_client, b, after=after.isoformat(), before=before.isoformat())
    assert len(only_date.json()["items"]) == 2
    naive = _search(api_client, b, q="dated", after="2026-03-29T01:30:00")
    assert naive.status_code == 422
    assert naive.json()["error"]["code"] == "search_time_zone_required"
    inverted = _search(api_client, b, after=before.isoformat(), before=after.isoformat())
    assert inverted.json()["error"]["code"] == "search_range_invalid"


async def test_search_predicates_use_indexes(
    api_client: TestClient, integration_settings: Settings
) -> None:
    a, _ = _account(api_client, "index_a")
    b, _ = _account(api_client, "index_b")
    _, general, _ = _community_with_member(api_client, a, b)
    _message(api_client, general, a, "indexed needle", "i1")
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(text("SET LOCAL enable_seqscan = off"))
            text_plan = "\n".join(
                (
                    await session.scalars(
                        text(
                            "EXPLAIN SELECT id FROM messages "
                            "WHERE deleted_at IS NULL AND content ILIKE '%needle%'"
                        )
                    )
                ).all()
            )
            scope_plan = "\n".join(
                (
                    await session.scalars(
                        text(
                            "EXPLAIN SELECT id FROM messages WHERE scope_key = ANY(:keys) "
                            "AND deleted_at IS NULL AND created_at >= :after "
                            "ORDER BY created_at DESC, id DESC LIMIT 26"
                        ),
                        {"keys": [f"c:{general}"], "after": datetime(2026, 1, 1, tzinfo=UTC)},
                    )
                ).all()
            )
            author_plan = "\n".join(
                (
                    await session.scalars(
                        text(
                            "EXPLAIN SELECT id FROM messages WHERE author_id = :author "
                            "ORDER BY created_at DESC, id DESC LIMIT 26"
                        ),
                        {"author": uuid4()},
                    )
                ).all()
            )
    finally:
        await database.close()
    assert "ix_messages_content_trgm" in text_plan
    assert "ix_messages_scope_created" in scope_plan
    assert "ix_messages_author_created" in author_plan
