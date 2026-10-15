"""Read-only inventory of historical READY candidates; never deletes any bytes."""

from __future__ import annotations

import argparse
import asyncio
import json
from datetime import datetime

from sqlalchemy import exists, or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.config import Settings
from orbitchat.db.models import (
    CommunityServer,
    MessageAttachment,
    StorageObject,
    UploadPurpose,
    UploadState,
    UserProfile,
)
from orbitchat.db.session import Database


async def candidates(
    session: AsyncSession, *, before: datetime, limit: int = 100
) -> list[StorageObject]:
    if before.tzinfo is None:
        raise ValueError("before must include a timezone")
    if not 1 <= limit <= 1000:
        raise ValueError("limit must be between 1 and 1000 (report page size)")
    return list(
        await session.scalars(
            select(StorageObject)
            .where(
                StorageObject.state == UploadState.READY,
                StorageObject.completed_at < before,
                StorageObject.purpose.in_((UploadPurpose.ATTACHMENT, UploadPurpose.VOICE_MESSAGE)),
                ~exists().where(MessageAttachment.storage_object_id == StorageObject.id),
                ~exists().where(
                    or_(
                        UserProfile.avatar_storage_id == StorageObject.id,
                        UserProfile.banner_storage_id == StorageObject.id,
                    )
                ),
                ~exists().where(CommunityServer.icon_storage_id == StorageObject.id),
            )
            .order_by(StorageObject.completed_at, StorageObject.id)
            .limit(limit)
        )
    )


async def report(before: datetime, limit: int) -> None:
    database = Database(Settings())
    try:
        async with database.sessions() as session:
            # Enforce read-only even if this reporting function is later extended.
            from sqlalchemy import text

            await session.execute(text("SET TRANSACTION READ ONLY"))
            rows = await candidates(session, before=before, limit=limit)
            print(
                json.dumps(
                    {
                        "dry_run": True,
                        "before": before.isoformat(),
                        "page_limit": limit,
                        "candidates": [
                            {
                                "id": str(row.id),
                                "completed_at": row.completed_at.isoformat()
                                if row.completed_at
                                else None,
                                "bytes": row.actual_size,
                            }
                            for row in rows
                        ],
                        "warning": (
                            "Unattached READY can still be awaiting message submission. "
                            "Review manually; no deletion performed."
                        ),
                    }
                )
            )
    finally:
        await database.close()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", required=True, type=datetime.fromisoformat)
    parser.add_argument("--limit", type=int, default=100)
    args = parser.parse_args()
    asyncio.run(report(args.before, args.limit))


if __name__ == "__main__":
    main()
