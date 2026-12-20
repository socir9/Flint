from __future__ import annotations

from dataclasses import dataclass

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.adapters.redis import RedisAdapter
from orbitchat.adapters.storage import StorageAdapter
from orbitchat.auth.checks import SessionCheckBatch
from orbitchat.config import Settings
from orbitchat.core.metrics import HttpMetrics
from orbitchat.db.session import Database
from orbitchat.moderation.evictions import VoiceEvictionWorker
from orbitchat.realtime.publisher import OutboxPublisher
from orbitchat.realtime.push import FirebasePush
from orbitchat.uploads.budget import SharedSpoolBudget
from orbitchat.uploads.playback import PlaybackReader
from orbitchat.uploads.scanner import MalwareScanner, create_scanner
from orbitchat.uploads.transcode import PlaybackTranscoder
from orbitchat.uploads.worker import MultipartWorker


@dataclass(slots=True)
class ApplicationResources:
    database: Database
    redis: RedisAdapter
    storage: StorageAdapter
    scanner: MalwareScanner
    livekit: LiveKitAdapter
    outbox_publisher: OutboxPublisher
    voice_evictions: VoiceEvictionWorker
    multipart_worker: MultipartWorker
    spool_budget: SharedSpoolBudget
    session_checks: SessionCheckBatch
    playback: PlaybackReader
    playback_transcoder: PlaybackTranscoder

    @classmethod
    def create(cls, settings: Settings, metrics: HttpMetrics | None = None) -> ApplicationResources:
        database = Database(settings, metrics)
        redis = RedisAdapter(settings.redis_url)
        livekit = LiveKitAdapter(settings)
        storage = StorageAdapter(settings, metrics)
        push = FirebasePush(settings)
        return cls(
            database=database,
            redis=redis,
            storage=storage,
            scanner=create_scanner(settings),
            livekit=livekit,
            outbox_publisher=OutboxPublisher(
                database,
                redis,
                poll_seconds=settings.realtime_outbox_poll_seconds,
                push=push,
            ),
            voice_evictions=VoiceEvictionWorker(
                database,
                livekit,
                poll_seconds=settings.voice_eviction_poll_seconds,
                reconcile_seconds=settings.voice_reconcile_seconds,
            ),
            multipart_worker=MultipartWorker(database, storage, settings),
            spool_budget=SharedSpoolBudget(database, settings),
            session_checks=SessionCheckBatch(database),
            playback=PlaybackReader(storage),
            playback_transcoder=PlaybackTranscoder(storage),
        )

    async def start(self, *, realtime: bool = True, voice_evictions: bool = True) -> None:
        await self.multipart_worker.start()
        # Voice eviction is a security control and must not depend on realtime publishing.
        if realtime:
            await self.outbox_publisher.start()
        if voice_evictions:
            await self.voice_evictions.start()

    async def close(self) -> None:
        await self.session_checks.close()
        await self.multipart_worker.close()
        await self.voice_evictions.close()
        await self.outbox_publisher.close()
        await self.redis.close()
        await self.database.close()
