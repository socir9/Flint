from __future__ import annotations

import argparse
import asyncio
import re
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import select

from orbitchat.config import get_settings
from orbitchat.db.models import StorageObject, UploadState
from orbitchat.resources import ApplicationResources


async def sweep_orphans(
    resources: ApplicationResources,
    *,
    prefix: str,
    after: str | None = None,
    limit: int = 100,
    grace_seconds: int = 86400,
    delete: bool = False,
) -> tuple[int, int, str | None]:
    """One bounded page. Dry-run by default; lock metadata to fence publication.

    Quarantined uploads may own uncommitted candidates, so retain every such key.
    Never inspect other prefixes, multipart parts, recent objects or referenced keys.
    """
    if prefix not in {"verified/", "uploads/"} or not 1 <= limit <= 1000 or grace_seconds < 86400:
        raise ValueError("invalid orphan sweep scope, limit or grace period")
    objects = await resources.storage.object_page(prefix, after, limit)
    cutoff = datetime.now(UTC) - timedelta(seconds=grace_seconds)
    eligible = deleted = 0
    for item in objects:
        key = item.object_name
        if key is None or item.last_modified is None or item.last_modified >= cutoff:
            continue
        pattern = (
            r"verified/([0-9a-f]{32})/[0-9a-f]{32}"
            if prefix == "verified/"
            else r"uploads/[0-9a-f-]{36}/\d{4}/\d{2}/\d{2}/([0-9a-f]{32})"
        )
        match = re.fullmatch(pattern, key, flags=re.ASCII)
        if match is None:
            continue
        async with resources.database.sessions() as session:
            upload = await session.scalar(
                select(StorageObject)
                .where(StorageObject.id == UUID(match.group(1)))
                .with_for_update()
                .execution_options(populate_existing=True)
            )
            if upload is not None and (
                upload.object_key == key or upload.state is UploadState.QUARANTINED
            ):
                continue
            # Defensive reference check also covers legacy metadata/key layouts.
            reference = await session.scalar(
                select(StorageObject.id).where(StorageObject.object_key == key)
            )
            if reference is not None:
                continue
            eligible += 1
            if delete:
                await resources.storage.delete(key)
                deleted += 1
            await session.commit()
    return eligible, deleted, objects[-1].object_name if objects else None


async def _run(args: argparse.Namespace) -> tuple[int, int, str | None]:
    resources = ApplicationResources.create(get_settings())
    try:
        return await sweep_orphans(
            resources,
            prefix=args.prefix,
            after=args.after,
            limit=args.limit,
            grace_seconds=args.grace_seconds,
            delete=args.delete,
        )
    finally:
        await resources.close()


def main() -> None:
    parser = argparse.ArgumentParser(description="Inspect one page of old orphaned upload objects")
    parser.add_argument("--prefix", choices=["verified/", "uploads/"], required=True)
    parser.add_argument("--after")
    parser.add_argument("--limit", type=int, default=100)
    parser.add_argument("--grace-seconds", type=int, default=86400)
    parser.add_argument(
        "--delete", action="store_true", help="Delete eligible objects; default is dry-run"
    )
    args = parser.parse_args()
    eligible, deleted, cursor = asyncio.run(_run(args))
    print(f"eligible_objects={eligible} deleted_objects={deleted} next_after={cursor or 'none'}")


if __name__ == "__main__":
    main()
