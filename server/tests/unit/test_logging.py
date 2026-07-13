from __future__ import annotations

import json
import logging

from orbitchat.config import Settings
from orbitchat.core.logging import (
    JsonFormatter,
    RedactingFormatter,
    RedactionFilter,
    configure_logging,
)


def test_log_filter_redacts_authentication_secrets() -> None:
    record = logging.LogRecord(
        "test",
        logging.INFO,
        __file__,
        1,
        (
            "Authorization Bearer abc.def.ghi password=hunter2 refresh_token=opaque "
            'metrics_token:"metrics-secret" postgresql://user:database-secret@postgres/db'
        ),
        (),
        None,
    )
    assert RedactionFilter().filter(record)
    rendered = record.getMessage()
    assert "abc.def.ghi" not in rendered
    assert "hunter2" not in rendered
    assert "opaque" not in rendered
    assert "metrics-secret" not in rendered
    assert "database-secret" not in rendered
    assert rendered.count("[REDACTED]") == 5


def test_formatters_redact_exception_text() -> None:
    try:
        raise RuntimeError("password=exception-secret Bearer exception.jwt.token")
    except RuntimeError as exc:
        record = logging.LogRecord(
            "test",
            logging.ERROR,
            __file__,
            1,
            "request failed",
            (),
            (type(exc), exc, exc.__traceback__),
        )

    human = RedactingFormatter("%(message)s").format(record)
    structured = JsonFormatter().format(record)
    assert "exception-secret" not in human
    assert "exception.jwt.token" not in human
    assert "exception-secret" not in structured
    assert "exception.jwt.token" not in structured


def test_json_formatter_emits_safe_structured_http_fields() -> None:
    record = logging.LogRecord("orbitchat.http", logging.INFO, __file__, 1, "completed", (), None)
    record.request_id = "request-123"
    record.http_method = "GET"
    record.http_route = "/api/v1/invites/{code}"
    record.http_status = 404
    record.latency_ms = 1.25
    record.error_class = "4xx"

    payload = json.loads(JsonFormatter().format(record))
    assert payload["message"] == "completed"
    assert payload["request_id"] == "request-123"
    assert payload["http_route"] == "/api/v1/invites/{code}"
    assert payload["http_status"] == 404
    assert "invite-code" not in str(payload)


def test_json_logging_configuration_installs_structured_redacting_handler() -> None:
    root = logging.getLogger()
    original_handlers = root.handlers[:]
    original_level = root.level
    try:
        configure_logging(Settings(environment="test", log_format="json", log_level="warning"))
        assert len(root.handlers) == 1
        handler = root.handlers[0]
        assert isinstance(handler.formatter, JsonFormatter)
        assert any(isinstance(item, RedactionFilter) for item in handler.filters)
        assert root.level == logging.WARNING
    finally:
        root.handlers[:] = original_handlers
        root.setLevel(original_level)
