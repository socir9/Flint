from __future__ import annotations

from uuid import UUID

import pytest

from orbitchat.core.ids import uuid7, uuid7_timestamp


def test_uuid7_is_valid_and_monotonic() -> None:
    identifiers = [uuid7() for _ in range(100)]
    assert all(identifier.version == 7 for identifier in identifiers)
    assert all(identifier.variant == "specified in RFC 4122" for identifier in identifiers)
    assert identifiers == sorted(identifiers)
    assert len(set(identifiers)) == len(identifiers)


def test_uuid7_timestamp_rejects_another_version() -> None:
    with pytest.raises(ValueError, match="not UUIDv7"):
        uuid7_timestamp(UUID("12345678-1234-4234-8234-123456789abc"))
