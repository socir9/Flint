from __future__ import annotations

from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock, MagicMock

import pytest
from sqlalchemy.exc import IntegrityError

from orbitchat.auth.service import AuthContext
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import FriendRequest, FriendRequestState
from orbitchat.relationships import service as relationship_module
from orbitchat.relationships.service import RelationshipService, canonical_friendship


class CommitConflictSession:
    def __init__(self, scalar_result: object | None = None) -> None:
        self.scalar_result = scalar_result
        self.added: list[object] = []
        self.rollbacks = 0

    async def scalar(self, _statement: object) -> object | None:
        return self.scalar_result

    def add(self, value: object) -> None:
        self.added.append(value)

    async def flush(self) -> None:
        for value in self.added:
            if isinstance(value, FriendRequest) and value.id is None:
                value.id = uuid7()

    async def commit(self) -> None:
        raise IntegrityError("commit", {}, RuntimeError("deterministic duplicate"))

    async def rollback(self) -> None:
        self.rollbacks += 1


def context(user_id: object) -> AuthContext:
    return cast(
        AuthContext,
        SimpleNamespace(user=SimpleNamespace(id=user_id), session=SimpleNamespace(id=uuid7())),
    )


async def test_friend_request_commit_conflict_rolls_back_as_pending_conflict(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    sender_id = uuid7()
    recipient_id = uuid7()
    session = CommitConflictSession()
    service = RelationshipService(cast(Any, session))
    service._lock_pair = AsyncMock()  # type: ignore[method-assign]
    service._blocked = AsyncMock(return_value=False)  # type: ignore[method-assign]
    service._friendship = AsyncMock(return_value=None)  # type: ignore[method-assign]
    monkeypatch.setattr(relationship_module, "enqueue_event", AsyncMock())
    audit = MagicMock()
    monkeypatch.setattr(relationship_module, "add_audit_event", audit)

    with pytest.raises(ApiError) as captured:
        await service.create_friend_request(context(sender_id), recipient_id, "request-conflict")

    assert captured.value.status_code == 409
    assert captured.value.code == "friend_request_pending"
    assert session.rollbacks == 1
    assert len(session.added) == 1
    created = cast(FriendRequest, session.added[0])
    assert created.sender_id == sender_id
    assert created.recipient_id == recipient_id
    assert created.state is FriendRequestState.PENDING
    audit.assert_called_once()


async def test_friend_accept_commit_conflict_rolls_back_as_existing_friendship(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    sender_id = uuid7()
    recipient_id = uuid7()
    low, high = canonical_friendship(sender_id, recipient_id)
    friend_request = FriendRequest(
        id=uuid7(),
        sender_id=sender_id,
        recipient_id=recipient_id,
        pair_low_id=low,
        pair_high_id=high,
        state=FriendRequestState.PENDING,
        created_at=datetime.now(UTC),
        responded_at=None,
    )
    session = CommitConflictSession(friend_request)
    service = RelationshipService(cast(Any, session))
    service._lock_pair = AsyncMock()  # type: ignore[method-assign]
    service._blocked = AsyncMock(return_value=False)  # type: ignore[method-assign]
    monkeypatch.setattr(relationship_module, "enqueue_events", AsyncMock())
    monkeypatch.setattr(relationship_module, "add_audit_event", MagicMock())

    with pytest.raises(ApiError) as captured:
        await service.respond_to_friend_request(
            context(recipient_id),
            friend_request.id,
            accept=True,
            request_id="accept-conflict",
        )

    assert captured.value.status_code == 409
    assert captured.value.code == "already_friends"
    assert session.rollbacks == 1
    assert friend_request.responded_at is not None
    assert any(value.__class__.__name__ == "Friendship" for value in session.added)


async def test_missing_joined_user_summary_is_not_exposed() -> None:
    class MissingResult:
        def one_or_none(self) -> None:
            return None

    class MissingSummarySession:
        async def execute(self, _statement: object) -> MissingResult:
            return MissingResult()

    service = RelationshipService(cast(Any, MissingSummarySession()))

    with pytest.raises(ApiError) as captured:
        await service._user_summary(uuid7())

    assert captured.value.status_code == 404
    assert captured.value.code == "user_not_found"
