from __future__ import annotations

import pytest

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.pagination import decode_cursor, encode_cursor


def test_signed_cursor_round_trip() -> None:
    settings = Settings(environment="test", privacy_hmac_secret="cursor-secret")
    cursor = encode_cursor({"id": "abc", "sort": "value"}, settings)
    assert decode_cursor(cursor, settings) == {"id": "abc", "sort": "value"}


def test_signed_cursor_rejects_tampering_and_wrong_secret() -> None:
    settings = Settings(environment="test", privacy_hmac_secret="cursor-secret")
    cursor = encode_cursor({"id": "abc"}, settings)
    tampered = f"{cursor[:-1]}{'A' if cursor[-1] != 'A' else 'B'}"
    with pytest.raises(ApiError) as tampered_error:
        decode_cursor(tampered, settings)
    assert tampered_error.value.code == "invalid_cursor"
    with pytest.raises(ApiError):
        decode_cursor(cursor, Settings(environment="test", privacy_hmac_secret="another-secret"))
