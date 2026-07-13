from __future__ import annotations

from typing import cast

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


@pytest.mark.parametrize(
    "payload",
    [
        {},
        {"id": 42},
    ],
)
def test_signed_cursor_rejects_empty_and_non_string_payloads(payload: object) -> None:
    settings = Settings(environment="test", privacy_hmac_secret="cursor-secret")
    cursor = encode_cursor(cast(dict[str, str], payload), settings)

    with pytest.raises(ApiError) as error:
        decode_cursor(cursor, settings)

    assert error.value.status_code == 400
    assert error.value.code == "invalid_cursor"
    assert error.value.message == "Pagination cursor is invalid"
