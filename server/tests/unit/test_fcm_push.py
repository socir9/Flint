from __future__ import annotations

from datetime import UTC, datetime
from types import SimpleNamespace
from unittest.mock import AsyncMock
from uuid import uuid4

import pytest

from orbitchat.realtime.push import FirebasePush
from orbitchat.realtime.schemas import RealtimeEvent


@pytest.mark.asyncio
async def test_fcm_push_sends_private_high_priority_preview() -> None:
    recipient = uuid4()
    token = "fcm-token-" + "x" * 20
    push = object.__new__(FirebasePush)
    push.project_id = "flint-test"
    push._session = object()
    push._send = lambda token, conversation, message_id, body: (
        calls.append((token, conversation, message_id, body)) or True
    )
    calls: list[tuple[str, str, str, str]] = []
    session = SimpleNamespace(
        scalars=AsyncMock(return_value=SimpleNamespace(all=lambda: [SimpleNamespace(token=token)]))
    )
    message_id = uuid4()
    conversation_id = uuid4()
    event = RealtimeEvent(
        event_id=uuid4(),
        type="message.created",
        sequence=1,
        occurred_at=datetime.now(UTC),
        data={
            "message": {
                "id": str(message_id),
                "author_id": str(uuid4()),
                "direct_conversation_id": str(conversation_id),
                "content": "hello from Flint",
                "attachments": [],
            }
        },
    )

    await push.deliver(session, recipient, event)

    assert calls == [(token, str(conversation_id), str(message_id), "hello from Flint")]


@pytest.mark.asyncio
async def test_fcm_push_ignores_sender_and_disabled_configuration() -> None:
    recipient = uuid4()
    push = object.__new__(FirebasePush)
    push.project_id = None
    push._session = None
    session = SimpleNamespace(scalars=AsyncMock())
    event = RealtimeEvent(
        event_id=uuid4(),
        type="message.created",
        sequence=1,
        occurred_at=datetime.now(UTC),
        data={"message": {"author_id": str(recipient), "content": "self"}},
    )

    await push.deliver(session, recipient, event)

    session.scalars.assert_not_awaited()
