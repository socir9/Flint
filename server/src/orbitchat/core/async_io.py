from __future__ import annotations

import asyncio

from anyio import CancelScope


async def finish_owned_task[T](task: asyncio.Task[T]) -> T:
    """After cancellation, retain ownership until an uninterruptible worker finishes.

    asyncio.to_thread does not stop its thread when its awaiter is cancelled. Repeated
    request cancellation must not let a caller close a file still used by that thread.
    Only cleanup paths call this helper; their outer handler re-raises cancellation.
    """
    with CancelScope(shield=True):
        while True:
            try:
                return await asyncio.shield(task)
            except asyncio.CancelledError:
                if task.done():
                    return task.result()
    raise asyncio.CancelledError
