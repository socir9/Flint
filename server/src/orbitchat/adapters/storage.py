from __future__ import annotations

import asyncio
import contextlib
import time
import warnings
from collections.abc import Callable
from datetime import UTC, datetime, timedelta
from itertools import islice
from typing import Any, BinaryIO, Protocol, cast

from minio import Minio
from minio.datatypes import Object, Part, PostPolicy, Upload
from urllib3 import PoolManager, Retry, Timeout
from urllib3.exceptions import HTTPError

from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.metrics import HttpMetrics


class StorageResponse(Protocol):
    def read(self, amount: int | None = None) -> bytes: ...

    def close(self) -> None: ...

    def release_conn(self) -> None: ...


class MultipartMinio(Minio):
    """Version-pinned MinIO multipart surface; private calls remain in the SDK subclass."""

    def create_multipart(self, bucket: str, key: str) -> str:
        return self._create_multipart_upload(
            bucket, key, {"Content-Type": "application/octet-stream"}
        )

    def list_parts(self, bucket: str, key: str, upload_id: str) -> list[Part]:
        parts: list[Part] = []
        marker: str | None = None
        for _ in range(11):
            page = self._list_parts(
                bucket, key, upload_id, max_parts=1000, part_number_marker=marker
            )
            parts.extend(page.parts)
            if not page.is_truncated:
                return parts
            marker = page.next_part_number_marker
        raise ValueError("multipart part capacity exceeded")

    def finish_multipart(self, bucket: str, key: str, upload_id: str, parts: list[Part]) -> None:
        self._complete_multipart_upload(bucket, key, upload_id, parts)

    def abort_multipart(self, bucket: str, key: str, upload_id: str) -> None:
        self._abort_multipart_upload(bucket, key, upload_id)

    def multipart_sessions(self, bucket: str, key: str) -> list[Upload]:
        page = self._list_multipart_uploads(bucket, prefix=key, max_uploads=1000)
        if page.is_truncated:
            raise RuntimeError("multipart intent session capacity exceeded")
        return [item for item in page.uploads if item.object_name == key]


class StorageAdapter:
    def __init__(self, settings: Settings, metrics: HttpMetrics | None = None) -> None:
        self.metrics = metrics
        self.bucket = settings.minio_bucket
        self.public_base_url = (
            f"{'https' if settings.minio_public_secure else 'http'}://"
            f"{settings.minio_public_endpoint}/{self.bucket}"
        )
        pool = PoolManager(
            timeout=Timeout(connect=10, read=30),
            maxsize=16,
            retries=Retry(total=2, backoff_factor=0.2),
        )
        self.client = MultipartMinio(
            settings.minio_endpoint,
            access_key=settings.minio_access_key,
            secret_key=settings.minio_secret_key.get_secret_value(),
            secure=settings.minio_secure,
            region=settings.minio_region,
            http_client=pool,
        )
        self.public_client = Minio(
            settings.minio_public_endpoint,
            access_key=settings.minio_access_key,
            secret_key=settings.minio_secret_key.get_secret_value(),
            secure=settings.minio_public_secure,
            region=settings.minio_region,
            http_client=pool,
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
        try:
            await asyncio.to_thread(self.client.remove_object, self.bucket, object_key)
        except HTTPError as exc:
            raise OSError("storage transport unavailable") from exc

    async def playback_url(self, key: str) -> str:
        """Private decoder authority; never returned to a client or logged."""
        return await self._multipart_io(
            self.client.get_presigned_url, "GET", self.bucket, key, expires=timedelta(hours=24)
        )

    # MinIO 7.2.20 exposes S3 multipart primitives through these SDK methods.
    # Keep the version-specific surface confined to this adapter (locked in uv.lock).
    async def create_multipart(self, key: str) -> str:
        return await self._multipart_io(
            self.client.create_multipart,
            self.bucket,
            key,
        )

    async def multipart_parts(self, key: str, upload_id: str) -> list[Part]:
        return await self._multipart_io(self.client.list_parts, self.bucket, key, upload_id)

    async def part_url(self, key: str, upload_id: str, number: int, ttl: int) -> str:
        return await self._multipart_io(
            self.public_client.get_presigned_url,
            "PUT",
            self.bucket,
            key,
            expires=timedelta(seconds=ttl),
            extra_query_params={"uploadId": upload_id, "partNumber": str(number)},
        )

    async def complete_multipart(self, key: str, upload_id: str, parts: list[Part]) -> None:
        await self._multipart_io(self.client.finish_multipart, self.bucket, key, upload_id, parts)

    async def abort_multipart(self, key: str, upload_id: str) -> None:
        await self._multipart_io(self.client.abort_multipart, self.bucket, key, upload_id)

    async def multipart_sessions(self, key: str) -> list[Upload]:
        return await self._multipart_io(self.client.multipart_sessions, self.bucket, key)

    async def _multipart_io[T](self, call: Callable[..., T], *args: Any, **kwargs: Any) -> T:
        task = asyncio.create_task(asyncio.to_thread(call, *args, **kwargs))
        try:
            return await asyncio.shield(task)
        except asyncio.CancelledError:
            with contextlib.suppress(Exception):
                await finish_owned_task(task)
            raise
        except HTTPError as exc:
            if self.metrics:
                self.metrics.increment("multipart_storage_errors_total")
            raise OSError("storage transport unavailable") from exc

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
