from __future__ import annotations

from uuid import UUID

import pytest
from pydantic import ValidationError

from orbitchat.communities.schemas import PermissionOverrideRequest
from orbitchat.core.errors import ApiError
from orbitchat.db.models import ALL_PERMISSIONS, Permission
from orbitchat.permissions.service import apply_overrides, validate_permission_bits
from orbitchat.relationships.service import canonical_friendship, direct_conversation_key


def test_permission_overrides_apply_in_everyone_role_member_order() -> None:
    base = int(Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES | Permission.CONNECT)
    result = apply_overrides(
        base,
        everyone_deny=int(Permission.SEND_MESSAGES | Permission.CONNECT),
        everyone_allow=int(Permission.STREAM),
        role_deny=int(Permission.VIEW_CHANNEL),
        role_allow=int(Permission.SEND_MESSAGES),
        member_deny=int(Permission.STREAM),
        member_allow=int(Permission.VIEW_CHANNEL),
    )
    assert result == int(Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES)


@pytest.mark.parametrize("invalid", [-1, ALL_PERMISSIONS | (1 << 20)])
def test_invalid_permission_bits_are_rejected(invalid: int) -> None:
    with pytest.raises(ApiError) as error:
        validate_permission_bits(invalid)
    assert error.value.code == "invalid_permissions"


def test_valid_permission_bits_are_accepted() -> None:
    validate_permission_bits(int(Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES))


def test_permission_payload_requires_disjoint_allow_and_deny() -> None:
    with pytest.raises(ValidationError):
        PermissionOverrideRequest(
            allow_permissions=int(Permission.VIEW_CHANNEL),
            deny_permissions=int(Permission.VIEW_CHANNEL),
        )


def test_canonical_relationship_order_and_direct_key() -> None:
    high = UUID("ffffffff-ffff-ffff-ffff-ffffffffffff")
    low = UUID("00000000-0000-0000-0000-000000000001")
    assert canonical_friendship(high, low) == (low, high)
    assert direct_conversation_key(high, low) == f"{low}:{high}"
    with pytest.raises(ApiError) as error:
        canonical_friendship(low, low)
    assert error.value.code == "self_relationship"
