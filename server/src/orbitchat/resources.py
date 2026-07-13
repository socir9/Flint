from __future__ import annotations

from dataclasses import dataclass

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.adapters.storage import StorageAdapter
from orbitchat.config import Settings
from orbitchat.db.session import Database


@dataclass(slots=True)
class ApplicationResources:
    database: Database
    redis: RedisAdapter
    storage: StorageAdapter

    @classmethod
    def create(cls, settings: Settings) -> ApplicationResources:
        return cls(
            database=Database(settings),
            redis=RedisAdapter(settings.redis_url),
            storage=StorageAdapter(settings),
        )

    async def close(self) -> None:
        await self.redis.close()
        await self.database.close()
