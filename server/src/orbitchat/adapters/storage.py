from __future__ import annotations

import asyncio
import warnings
from datetime import UTC, datetime, timedelta
from typing import Protocol, cast

from minio import Minio
from minio.datatypes import Object, PostPolicy

from orbitchat.config import Settings


class StorageResponse(Protocol):
    def read(self, amount: int | None = None) -> bytes: ...

    def close(self) -> None: ...

    def release_conn(self) -> None: ...


class StorageAdapter:
    def __init__(self, settings: Settings) -> None:
        self.bucket = settings.minio_bucket
        self.public_base_url = (
            f"{'https' if settings.minio_public_secure else 'http'}://"
            f"{settings.minio_public_endpoint}/{self.bucket}"
        )
        self.client = Minio(
            settings.minio_endpoint,
            access_key=settings.minio_access_key,
            secret_key=settings.minio_secret_key.get_secret_value(),
            secure=settings.minio_secure,
            region=settings.minio_region,
        )
        self.public_client = Minio(
            settings.minio_public_endpoint,
            access_key=settings.minio_access_key,
            secret_key=settings.minio_secret_key.get_secret_value(),
            secure=settings.minio_public_secure,
            region=settings.minio_region,
        )

    def _bucket_exists(self) -> bool:
        return bool(self.client.bucket_exists(self.bucket))

    async def ping(self) -> None:
        exists = await asyncio.to_thread(self._bucket_exists)
        if not exists:
            raise ConnectionError(f"configured storage bucket {self.bucket!r} does not exist")

    async def presigned_post(
        self,
        object_key: str,
        content_type: str,
        size: int,
        expires_seconds: int,
    ) -> tuple[str, dict[str, str]]:
        policy = PostPolicy(
            self.bucket,
            datetime.now(UTC) + timedelta(seconds=expires_seconds),
        )
        policy.add_equals_condition("key", object_key)
        policy.add_equals_condition("Content-Type", content_type)
        policy.add_content_length_range_condition(size, size)
        fields = await asyncio.to_thread(self._post_policy_fields, policy)
        fields["key"] = object_key
        fields["Content-Type"] = content_type
        return self.public_base_url, fields

    def _post_policy_fields(self, policy: PostPolicy) -> dict[str, str]:
        # MinIO Python 7.2.20 still calls datetime.utcnow internally even though
        # the SDK supports Python 3.12. Keep the suppression isolated to that
        # upstream signing call; application deprecations remain test failures.
        with warnings.catch_warnings():
            warnings.filterwarnings(
                "ignore",
                message=r"datetime\.datetime\.utcnow\(\) is deprecated.*",
                category=DeprecationWarning,
                module=r"minio\.datatypes",
            )
            return self.public_client.presigned_post_policy(policy)

    async def stat(self, object_key: str) -> Object:
        return await asyncio.to_thread(self.client.stat_object, self.bucket, object_key)

    async def get(self, object_key: str) -> StorageResponse:
        result = await asyncio.to_thread(self.client.get_object, self.bucket, object_key)
        return cast(StorageResponse, result)

    async def delete(self, object_key: str) -> None:
        await asyncio.to_thread(self.client.remove_object, self.bucket, object_key)
