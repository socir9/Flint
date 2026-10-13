from __future__ import annotations

from dataclasses import dataclass

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.adapters.redis import RedisAdapter
from orbitchat.adapters.storage import StorageAdapter
from orbitchat.config import Settings
from orbitchat.core.metrics import HttpMetrics
from orbitchat.db.session import Database
from orbitchat.moderation.evictions import VoiceEvictionWorker
from orbitchat.realtime.publisher import OutboxPublisher
from orbitchat.uploads.scanner import MalwareScanner, create_scanner


@dataclass(slots=True)
class ApplicationResources:
    database: Database
    redis: RedisAdapter
    storage: StorageAdapter
    scanner: MalwareScanner
    livekit: LiveKitAdapter
    outbox_publisher: OutboxPublisher
    voice_evictions: VoiceEvictionWorker

    @classmethod
    def create(cls, settings: Settings, metrics: HttpMetrics | None = None) -> ApplicationResources:
        database = Database(settings, metrics)
        redis = RedisAdapter(settings.redis_url)
        livekit = LiveKitAdapter(settings)
        return cls(
            database=database,
            redis=redis,
            storage=StorageAdapter(settings, metrics),
            scanner=create_scanner(settings),
            livekit=livekit,
            outbox_publisher=OutboxPublisher(
                database, redis, poll_seconds=settings.realtime_outbox_poll_seconds
            ),
            voice_evictions=VoiceEvictionWorker(
                database,
                livekit,
                poll_seconds=settings.voice_eviction_poll_seconds,
                reconcile_seconds=settings.voice_reconcile_seconds,
            ),
        )

    async def start(self, *, realtime: bool = True, voice_evictions: bool = True) -> None:
        # Voice eviction is a security control and must not depend on realtime publishing.
        if realtime:
            await self.outbox_publisher.start()
        if voice_evictions:
            await self.voice_evictions.start()

    async def close(self) -> None:
        await self.voice_evictions.close()
        await self.outbox_publisher.close()
        await self.redis.close()
        await self.database.close()
