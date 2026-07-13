from __future__ import annotations

import argparse
import asyncio

from orbitchat.config import get_settings
from orbitchat.resources import ApplicationResources
from orbitchat.uploads.service import UploadService


async def _run(limit: int) -> int:
    settings = get_settings()
    resources = ApplicationResources.create(settings)
    try:
        async with resources.database.sessions() as session:
            return await UploadService(
                session,
                resources.storage,
                resources.scanner,
                settings,
            ).cleanup_abandoned(limit=limit)
    finally:
        await resources.close()


def main() -> None:
    parser = argparse.ArgumentParser(description="Delete abandoned OrbitChat upload objects")
    parser.add_argument("--limit", type=int, default=100)
    args = parser.parse_args()
    if args.limit < 1 or args.limit > 10_000:
        parser.error("--limit must be between 1 and 10000")
    deleted = asyncio.run(_run(args.limit))
    print(f"deleted_uploads={deleted}")


if __name__ == "__main__":
    main()
