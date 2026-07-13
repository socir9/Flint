from __future__ import annotations

import argparse
import asyncio
import json
from dataclasses import asdict

from orbitchat.config import get_settings
from orbitchat.db.session import Database
from orbitchat.maintenance.service import RetentionCleanupResult, RetentionService


async def _run(limit: int) -> RetentionCleanupResult:
    settings = get_settings()
    database = Database(settings)
    try:
        async with database.sessions() as session:
            return await RetentionService(session, settings).cleanup(limit=limit)
    finally:
        await database.close()


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Delete bounded, safely expired realtime and media state"
    )
    parser.add_argument("--limit", type=int, default=1000)
    args = parser.parse_args()
    if not 1 <= args.limit <= 10_000:
        parser.error("--limit must be between 1 and 10000")
    result = asyncio.run(_run(args.limit))
    print(json.dumps(asdict(result), sort_keys=True))


if __name__ == "__main__":
    main()
