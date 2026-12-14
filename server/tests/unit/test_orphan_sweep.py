from datetime import UTC, datetime, timedelta
from types import SimpleNamespace
from unittest.mock import AsyncMock

import pytest

from orbitchat.db.models import UploadState
from orbitchat.uploads.orphans import sweep_orphans


@pytest.mark.parametrize("delete", [False, True])
async def test_orphan_sweep_retains_referenced_quarantined_recent_and_unknown_keys(
    delete: bool,
) -> None:
    old = datetime.now(UTC) - timedelta(days=2)
    keys = [f"verified/{i:032x}/{i:032x}" for i in range(1, 6)]
    objects = [SimpleNamespace(object_name=key, last_modified=old) for key in keys]
    objects[-1].last_modified = datetime.now(UTC)
    objects.append(SimpleNamespace(object_name="verified/unrecognized", last_modified=old))
    storage = AsyncMock()
    storage.object_page.return_value = objects
    session = AsyncMock()
    session.scalar.side_effect = [
        None,
        None,  # orphan
        SimpleNamespace(object_key=keys[1], state=UploadState.READY),
        SimpleNamespace(object_key="another", state=UploadState.QUARANTINED),
        None,
        "legacy-reference",
    ]
    db = SimpleNamespace(sessions=lambda: session)
    session.__aenter__.return_value = session
    resources = SimpleNamespace(storage=storage, database=db)
    eligible, deleted, cursor = await sweep_orphans(resources, prefix="verified/", delete=delete)
    assert (eligible, deleted, cursor) == (1, int(delete), "verified/unrecognized")
    if delete:
        storage.delete.assert_awaited_once_with(keys[0])
    else:
        storage.delete.assert_not_awaited()
    storage.object_page.assert_awaited_once_with("verified/", None, 100)


async def test_orphan_sweep_rejects_unsafe_scope_and_grace() -> None:
    for options in (
        {"prefix": ""},
        {"prefix": "verified/", "grace_seconds": 1},
        {"prefix": "verified/", "limit": 0},
    ):
        with pytest.raises(ValueError):
            await sweep_orphans(SimpleNamespace(), **options)
