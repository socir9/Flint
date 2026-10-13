import asyncio

import pytest
from minio.error import S3Error

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.config import Settings

pytestmark = pytest.mark.integration


async def test_bucket_scoped_identity_cannot_create_or_access_other_buckets() -> None:
    settings = Settings(environment="test")
    storage = StorageAdapter(settings)
    await storage.ping()
    with pytest.raises(S3Error) as denied:
        await asyncio.to_thread(storage.client.make_bucket, "remediation-forbidden")
    assert denied.value.code == "AccessDenied"
    buckets = await asyncio.to_thread(storage.client.list_buckets)
    assert {bucket.name for bucket in buckets} == {settings.minio_bucket}
    with pytest.raises(S3Error) as denied:
        await asyncio.to_thread(storage.client.bucket_exists, "remediation-other")
    assert denied.value.code == "AccessDenied"
