from __future__ import annotations

import asyncio
import io
import threading
from types import SimpleNamespace
from typing import Any, cast

import pytest

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.api.uploads import _stream_download
from orbitchat.uploads.service import AuthorizedDownload


async def _cancel_twice(task: asyncio.Task[Any]) -> None:
    task.cancel()
    await asyncio.sleep(0)
    task.cancel()
    await asyncio.sleep(0)


async def test_cancelled_promotion_retains_file_until_worker_finishes() -> None:
    entered = threading.Event()
    release = threading.Event()
    source = io.BytesIO(b"verified snapshot")
    completed: list[bytes] = []

    def put_object(_bucket: str, _key: str, file: Any, _size: int, **_kwargs: Any) -> None:
        entered.set()
        assert release.wait(5)
        assert not file.closed
        completed.append(file.read())

    storage = StorageAdapter.__new__(StorageAdapter)
    storage.bucket = "test"
    storage.client = cast(Any, SimpleNamespace(put_object=put_object))

    async def promote() -> None:
        try:
            await storage.put_file(
                "verified/test/attempt", source, len(source.getvalue()), "text/plain"
            )
        finally:
            source.close()

    task = asyncio.create_task(promote())
    assert await asyncio.to_thread(entered.wait, 5)
    await _cancel_twice(task)
    assert not source.closed
    release.set()
    with pytest.raises(asyncio.CancelledError):
        await task
    assert source.closed
    assert completed == [b"verified snapshot"]


async def test_cancelled_storage_open_closes_late_response() -> None:
    entered = threading.Event()
    release = threading.Event()
    events: list[str] = []

    def get_object(*_args: object) -> Any:
        entered.set()
        assert release.wait(5)
        return SimpleNamespace(
            close=lambda: events.append("close"), release_conn=lambda: events.append("release")
        )

    storage = StorageAdapter.__new__(StorageAdapter)
    storage.bucket = "test"
    storage.client = cast(Any, SimpleNamespace(get_object=get_object))
    task = asyncio.create_task(storage.get("verified/test/attempt"))
    assert await asyncio.to_thread(entered.wait, 5)
    await _cancel_twice(task)
    release.set()
    with pytest.raises(asyncio.CancelledError):
        await task
    assert events == ["close", "release"]


async def test_cancelled_download_finishes_read_before_releasing_response() -> None:
    entered = threading.Event()
    release = threading.Event()
    events: list[str] = []

    def read(_amount: int) -> bytes:
        entered.set()
        assert release.wait(5)
        assert not events
        events.append("read_finished")
        return b"chunk"

    response = SimpleNamespace(
        read=read,
        close=lambda: events.append("close"),
        release_conn=lambda: events.append("release"),
    )
    download = AuthorizedDownload(upload=cast(Any, None), response=response)
    stream = _stream_download(download)
    task = asyncio.create_task(anext(stream))
    assert await asyncio.to_thread(entered.wait, 5)
    await _cancel_twice(task)
    assert not events
    release.set()
    with pytest.raises(asyncio.CancelledError):
        await task
    assert events == ["read_finished", "close", "release"]
