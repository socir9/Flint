import pytest
from urllib3.exceptions import ReadTimeoutError

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.config import Settings
from orbitchat.core.metrics import HttpMetrics


async def test_multipart_transport_timeout_is_retryable_and_redacted(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    metrics = HttpMetrics()
    storage = StorageAdapter(Settings(environment="test"), metrics)

    def timeout(_bucket: str, _key: str) -> str:
        raise ReadTimeoutError(
            None, "/private-key?X-Amz-Signature=fixture", "private connection details"
        )

    monkeypatch.setattr(storage.client, "create_multipart", timeout)
    with pytest.raises(OSError, match="storage transport unavailable") as error:
        await storage.create_multipart("owned-fixture")
    assert "private" not in str(error.value)
    assert "orbitchat_multipart_storage_errors_total 1.000000" in metrics.render_prometheus()
