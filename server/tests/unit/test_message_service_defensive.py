from __future__ import annotations

from datetime import UTC, datetime
from types import SimpleNamespace
from typing import cast

import pytest

from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import Message
from orbitchat.messages.service import MessageService, message_scope_key


class DisappearingMessageSession:
    def __init__(self) -> None:
        self.deleted = False
        self.committed = False

    async def scalar(self, _statement: object) -> object:
        return object()

    async def get(self, _model: object, _identifier: object) -> None:
        return None

    async def delete(self, _value: object) -> None:
        self.deleted = True

    async def commit(self) -> None:
        self.committed = True


def invalid_message() -> Message:
    return Message(
        id=uuid7(),
        author_id=None,
        direct_conversation_id=None,
        channel_id=None,
        scope_key="invalid",
        content="invalid persisted scope",
        reply_to_id=None,
        created_at=datetime.now(UTC),
        edited_at=None,
        deleted_at=None,
        idempotency_key="defensive-invalid-scope",
        client_nonce=None,
    )


def test_message_scope_key_requires_exactly_one_target() -> None:
    channel_id = uuid7()
    conversation_id = uuid7()
    assert message_scope_key(channel_id=channel_id, conversation_id=None) == f"c:{channel_id}"
    assert (
        message_scope_key(channel_id=None, conversation_id=conversation_id)
        == f"d:{conversation_id}"
    )
    with pytest.raises(ValueError, match="exactly one"):
        message_scope_key(channel_id=None, conversation_id=None)
    with pytest.raises(ValueError, match="exactly one"):
        message_scope_key(channel_id=channel_id, conversation_id=conversation_id)


async def test_scope_for_corrupt_persisted_message_fails_closed() -> None:
    service = MessageService(DisappearingMessageSession(), Settings(environment="test"))  # type: ignore[arg-type]

    with pytest.raises(ApiError) as captured:
        await service.scope_for_message(uuid7(), invalid_message(), interactive=False)

    assert captured.value.status_code == 500
    assert captured.value.code == "message_scope_invalid"


async def test_reaction_removal_handles_message_disappearing_without_mutation() -> None:
    session = DisappearingMessageSession()
    service = MessageService(session, Settings(environment="test"))  # type: ignore[arg-type]

    with pytest.raises(ApiError) as captured:
        await service.remove_reaction(
            cast(AuthContext, SimpleNamespace(user=SimpleNamespace(id=uuid7()))),
            uuid7(),
            "rocket",
            "request-race",
        )

    assert captured.value.status_code == 404
    assert captured.value.code == "message_not_found"
    assert session.deleted is False
    assert session.committed is False
