from __future__ import annotations

import asyncio
import contextlib
import time
import warnings
from datetime import UTC, datetime, timedelta
from itertools import islice
from typing import BinaryIO, Protocol, cast

from minio import Minio
from minio.datatypes import Object, PostPolicy

from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.metrics import HttpMetrics


class StorageResponse(Protocol):
    def read(self, amount: int | None = None) -> bytes: ...

    def close(self) -> None: ...

    def release_conn(self) -> None: ...


class StorageAdapter:
    def __init__(self, settings: Settings, metrics: HttpMetrics | None = None) -> None:
        self.metrics = metrics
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
        started = time.perf_counter()
        metrics = getattr(self, "metrics", None)
        try:
            return await asyncio.to_thread(self.client.stat_object, self.bucket, object_key)
        except Exception:
            if metrics is not None:
                metrics.increment("storage_operation_errors_total")
            raise
        finally:
            if metrics is not None:
                metrics.increment("storage_operations_total")
                metrics.increment(
                    "storage_operation_duration_seconds_sum", time.perf_counter() - started
                )

    async def get(self, object_key: str, *, offset: int = 0, length: int = 0) -> StorageResponse:
        if offset or length:
            task = asyncio.create_task(
                asyncio.to_thread(
                    self.client.get_object, self.bucket, object_key, offset=offset, length=length
                )
            )
        else:
            task = asyncio.create_task(
                asyncio.to_thread(self.client.get_object, self.bucket, object_key)
            )
        try:
            result = await asyncio.shield(task)
        except asyncio.CancelledError:
            # A late response owns a pool connection even when the request went away.
            with contextlib.suppress(Exception):
                abandoned = await finish_owned_task(task)
                try:
                    abandoned.close()
                finally:
                    abandoned.release_conn()
            raise
        return cast(StorageResponse, result)

    async def delete(self, object_key: str) -> None:
        await asyncio.to_thread(self.client.remove_object, self.bucket, object_key)

    async def object_page(self, prefix: str, after: str | None, limit: int) -> list[Object]:
        def load() -> list[Object]:
            return list(
                islice(
                    self.client.list_objects(
                        self.bucket,
                        prefix=prefix,
                        recursive=True,
                        start_after=after,
                    ),
                    limit,
                )
            )

        return await asyncio.to_thread(load)

    async def put_file(
        self, object_key: str, source: BinaryIO, size: int, content_type: str
    ) -> None:
        """Publish a verified private spool; never re-read the mutable upload key."""
        source.seek(0)
        task = asyncio.create_task(
            asyncio.to_thread(
                self.client.put_object,
                self.bucket,
                object_key,
                source,
                size,
                content_type=content_type,
                num_parallel_uploads=1,
            )
        )
        try:
            await asyncio.shield(task)
        except asyncio.CancelledError:
            # The worker owns the file until put_object returns, including multipart abort.
            with contextlib.suppress(Exception):
                await finish_owned_task(task)
            raise
