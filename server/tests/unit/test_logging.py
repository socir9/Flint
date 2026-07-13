from __future__ import annotations

import logging

from orbitchat.core.logging import RedactionFilter


def test_log_filter_redacts_authentication_secrets() -> None:
    record = logging.LogRecord(
        "test",
        logging.INFO,
        __file__,
        1,
        "Authorization Bearer abc.def.ghi password=hunter2 refresh_token=opaque",
        (),
        None,
    )
    assert RedactionFilter().filter(record)
    rendered = record.getMessage()
    assert "abc.def.ghi" not in rendered
    assert "hunter2" not in rendered
    assert "opaque" not in rendered
    assert rendered.count("[REDACTED]") == 3
