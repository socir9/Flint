from __future__ import annotations

from datetime import UTC, datetime
from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

import pytest

from orbitchat.auth.service import AuthContext
from orbitchat.communities import server_service as server_module
from orbitchat.communities.common import highest_role_position, member_response
from orbitchat.communities.invite_service import InviteService
from orbitchat.communities.schemas import ServerUpdate
from orbitchat.communities.server_service import ServerService
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import Invite, ServerMember


class ScalarValues:
    def __init__(self, values: list[int]) -> None:
        self.values = values

    def all(self) -> list[int]:
        return self.values


class RolePositionSession:
    def __init__(self, values: list[int]) -> None:
        self.values = values

    async def scalars(self, _statement: object) -> ScalarValues:
        return ScalarValues(self.values)


async def test_highest_role_position_handles_no_roles_and_multiple_roles() -> None:
    member_id = uuid7()
    assert await highest_role_position(cast(Any, RolePositionSession([])), member_id) == 0
    assert await highest_role_position(cast(Any, RolePositionSession([0, 2, 7])), member_id) == 7


async def test_member_response_fails_closed_when_joined_account_is_missing() -> None:
    class MissingResult:
        def one_or_none(self) -> None:
            return None

    class MissingMemberSession:
        async def execute(self, _statement: object) -> MissingResult:
            return MissingResult()

    member = ServerMember(
        id=uuid7(),
        server_id=uuid7(),
        user_id=uuid7(),
        nickname=None,
        joined_at=datetime.now(UTC),
        state="active",
    )

    with pytest.raises(ApiError) as captured:
        await member_response(cast(Any, MissingMemberSession()), member)

    assert captured.value.status_code == 500
    assert captured.value.code == "member_user_missing"


async def test_invite_response_hides_dangling_server_reference() -> None:
    session = SimpleNamespace(get=AsyncMock(return_value=None))
    now = datetime.now(UTC)
    invite = Invite(
        id=uuid7(),
        code="dangling",
        server_id=uuid7(),
        channel_id=None,
        creator_id=uuid7(),
        created_at=now,
        expires_at=None,
        max_uses=None,
        uses=0,
        revoked_at=None,
    )

    with pytest.raises(ApiError) as captured:
        await InviteService(cast(Any, session))._response(invite)

    assert captured.value.status_code == 404
    assert captured.value.code == "invite_not_found"


async def test_server_update_handles_deletion_after_permission_check(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    session = SimpleNamespace(scalar=AsyncMock(return_value=None))
    context = cast(
        AuthContext,
        SimpleNamespace(user=SimpleNamespace(id=uuid7()), session=SimpleNamespace(id=uuid7())),
    )
    monkeypatch.setattr(server_module, "require_permission", AsyncMock())

    with pytest.raises(ApiError) as captured:
        await ServerService(cast(Any, session)).update(
            context, uuid7(), ServerUpdate(name="still absent"), "server-race"
        )

    assert captured.value.status_code == 404
    assert captured.value.code == "server_not_found"
