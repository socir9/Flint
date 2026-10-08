from __future__ import annotations

import json
import logging
import re
from datetime import UTC, datetime
from typing import Any

from orbitchat.config import Settings

_BEARER = re.compile(r"(?i)bearer\s+[A-Za-z0-9._~+\-/]+=*")
_SENSITIVE_ASSIGNMENT = re.compile(
    r"(?i)(\b(?:password|access_token|refresh_token|api_secret|secret_key|metrics_token)\b"
    r"\s*[:=]\s*)(?:\"[^\"]*\"|'[^']*'|[^\s,}]+)"
)
_URI_USERINFO = re.compile(r"(?i)([a-z][a-z0-9+.-]*://[^:/\s]+:)([^@\s]+)(@)")
_STRUCTURED_FIELDS = (
    "request_id",
    "http_method",
    "http_route",
    "http_status",
    "latency_ms",
    "error_class",
    "error_code",
    "operation_phase",
    "publish_source_count",
)


def _redact(value: str) -> str:
    value = _BEARER.sub("Bearer [REDACTED]", value)
    value = _SENSITIVE_ASSIGNMENT.sub(r"\1[REDACTED]", value)
    return _URI_USERINFO.sub(r"\1[REDACTED]\3", value)


class RedactionFilter(logging.Filter):
    def filter(self, record: logging.LogRecord) -> bool:
        record.msg = _redact(record.getMessage())
        record.args = ()
        return True


class RedactingFormatter(logging.Formatter):
    def format(self, record: logging.LogRecord) -> str:
        return _redact(super().format(record))


class JsonFormatter(logging.Formatter):
    def format(self, record: logging.LogRecord) -> str:
        payload: dict[str, Any] = {
            "timestamp": datetime.now(UTC).isoformat(),
            "level": record.levelname,
            "logger": record.name,
            "message": _redact(record.getMessage()),
        }
        if record.exc_info:
            payload["exception"] = _redact(self.formatException(record.exc_info))
        for field in _STRUCTURED_FIELDS:
            value = getattr(record, field, None)
            if value is not None:
                payload[field] = value
        return _redact(json.dumps(payload, separators=(",", ":"), ensure_ascii=False))


def configure_logging(settings: Settings) -> None:
    root = logging.getLogger()
    root.handlers.clear()
    handler = logging.StreamHandler()
    handler.addFilter(RedactionFilter())
    if settings.log_format == "json":
        handler.setFormatter(JsonFormatter())
    else:
        handler.setFormatter(RedactingFormatter("%(asctime)s %(levelname)s %(name)s %(message)s"))
    root.addHandler(handler)
    root.setLevel(settings.log_level.upper())
