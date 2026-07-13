from __future__ import annotations

from uuid import UUID

import pytest

from orbitchat.core import ids
from orbitchat.core.ids import uuid7, uuid7_timestamp


def test_uuid7_is_valid_and_monotonic() -> None:
    identifiers = [uuid7() for _ in range(100)]
    assert all(identifier.version == 7 for identifier in identifiers)
    assert all(identifier.variant == "specified in RFC 4122" for identifier in identifiers)
    assert identifiers == sorted(identifiers)
    assert len(set(identifiers)) == len(identifiers)
    assert uuid7_timestamp(identifiers[0]) <= uuid7_timestamp(identifiers[-1])


def test_uuid7_advances_timestamp_when_random_space_is_exhausted(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    milliseconds = 1_700_000_000_000
    monkeypatch.setattr(ids, "_last_milliseconds", milliseconds)
    monkeypatch.setattr(ids, "_last_random", ids._MAX_RANDOM)  # pyright: ignore[reportPrivateUsage]
    monkeypatch.setattr(ids.time, "time_ns", lambda: milliseconds * 1_000_000)

    identifier = uuid7()

    assert uuid7_timestamp(identifier) == milliseconds + 1
    assert identifier.version == 7
    assert identifier.variant == "specified in RFC 4122"


def test_uuid7_timestamp_rejects_another_version() -> None:
    with pytest.raises(ValueError, match="not UUIDv7"):
        uuid7_timestamp(UUID("12345678-1234-4234-8234-123456789abc"))
