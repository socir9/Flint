from __future__ import annotations

import secrets
import threading
import time
from uuid import UUID

_lock = threading.Lock()
_last_milliseconds = -1
_last_random = 0
_MAX_RANDOM = (1 << 74) - 1


def uuid7() -> UUID:
    """Return a monotonic UUIDv7 compatible with RFC 9562.

    UUIDv7 is not in Python 3.12's standard library. This generator uses the required 48-bit Unix
    millisecond timestamp and 74 cryptographically random bits. Within one process and millisecond,
    the random field increments to preserve sort order and prevent collisions.
    """

    global _last_milliseconds, _last_random
    milliseconds = time.time_ns() // 1_000_000
    with _lock:
        if milliseconds > _last_milliseconds:
            _last_milliseconds = milliseconds
            _last_random = secrets.randbits(74)
        else:
            milliseconds = _last_milliseconds
            _last_random = (_last_random + 1) & _MAX_RANDOM
            if _last_random == 0:
                _last_milliseconds += 1
                milliseconds = _last_milliseconds

        random_a = _last_random >> 62
        random_b = _last_random & ((1 << 62) - 1)

    value = milliseconds << 80
    value |= 0x7 << 76
    value |= random_a << 64
    value |= 0b10 << 62
    value |= random_b
    return UUID(int=value)


def uuid7_timestamp(identifier: UUID) -> int:
    """Return a UUIDv7 Unix timestamp in milliseconds, rejecting other UUID versions."""

    if identifier.version != 7:
        raise ValueError("identifier is not UUIDv7")
    return identifier.int >> 80
