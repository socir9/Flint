from __future__ import annotations

import asyncio
from datetime import timedelta
from functools import partial
from typing import Protocol, cast

from minio import Minio
from minio.datatypes import Object

from orbitchat.config import Settings


class StorageResponse(Protocol):
    def read(self, amount: int | None = None) -> bytes: ...

    def close(self) -> None: ...

    def release_conn(self) -> None: ...


class StorageAdapter:
    def __init__(self, settings: Settings) -> None:
        self.bucket = settings.minio_bucket
        self.client = Minio(
            settings.minio_endpoint,
            access_key=settings.minio_access_key,
            secret_key=settings.minio_secret_key.get_secret_value(),
            secure=settings.minio_secure,
        )

    def _bucket_exists(self) -> bool:
        return bool(self.client.bucket_exists(self.bucket))

    async def ping(self) -> None:
        exists = await asyncio.to_thread(self._bucket_exists)
        if not exists:
            raise ConnectionError(f"configured storage bucket {self.bucket!r} does not exist")

    async def presigned_put(self, object_key: str, expires_seconds: int) -> str:
        function = partial(
            self.client.presigned_put_object,
            self.bucket,
            object_key,
            expires=timedelta(seconds=expires_seconds),
        )
        return str(await asyncio.to_thread(function))

    async def presigned_get(
        self, object_key: str, filename: str, content_type: str, expires_seconds: int
    ) -> str:
        safe_filename = filename.replace('"', "").replace("\r", "").replace("\n", "")
        function = partial(
            self.client.presigned_get_object,
            self.bucket,
            object_key,
            expires=timedelta(seconds=expires_seconds),
            response_headers={
                "response-content-type": content_type,
                "response-content-disposition": f'attachment; filename="{safe_filename}"',
                "response-content-security-policy": "default-src 'none'; sandbox",
                "response-x-content-type-options": "nosniff",
            },
        )
        return str(await asyncio.to_thread(function))

    async def stat(self, object_key: str) -> Object:
        return await asyncio.to_thread(self.client.stat_object, self.bucket, object_key)

    async def get(self, object_key: str) -> StorageResponse:
        result = await asyncio.to_thread(self.client.get_object, self.bucket, object_key)
        return cast(StorageResponse, result)

    async def delete(self, object_key: str) -> None:
        await asyncio.to_thread(self.client.remove_object, self.bucket, object_key)
