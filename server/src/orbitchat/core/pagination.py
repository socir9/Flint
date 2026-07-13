from __future__ import annotations

import base64
import hashlib
import hmac
import json
from typing import cast

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError


def encode_cursor(payload: dict[str, str], settings: Settings) -> str:
    serialized = json.dumps(payload, sort_keys=True, separators=(",", ":")).encode("utf-8")
    signature = hmac.digest(
        settings.privacy_hmac_secret.get_secret_value().encode("utf-8"), serialized, hashlib.sha256
    )[:16]
    return base64.urlsafe_b64encode(serialized + signature).rstrip(b"=").decode("ascii")


def decode_cursor(cursor: str, settings: Settings) -> dict[str, str]:
    try:
        padded = cursor + "=" * (-len(cursor) % 4)
        raw = base64.urlsafe_b64decode(padded.encode("ascii"))
        serialized, supplied_signature = raw[:-16], raw[-16:]
        expected_signature = hmac.digest(
            settings.privacy_hmac_secret.get_secret_value().encode("utf-8"),
            serialized,
            hashlib.sha256,
        )[:16]
        if not hmac.compare_digest(supplied_signature, expected_signature):
            raise ValueError("signature mismatch")
        decoded: object = json.loads(serialized)
        if not isinstance(decoded, dict) or not decoded:
            raise ValueError("invalid payload")
        payload = cast(dict[object, object], decoded)
        if any(
            not isinstance(key, str) or not isinstance(value, str) for key, value in payload.items()
        ):
            raise ValueError("invalid payload")
        return {cast(str, key): cast(str, value) for key, value in payload.items()}
    except (ValueError, TypeError, json.JSONDecodeError, UnicodeDecodeError) as exc:
        raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
