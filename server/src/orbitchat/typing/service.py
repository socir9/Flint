from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.messages.service import MessageService
from orbitchat.realtime.ephemeral import publish_ephemeral_event


@dataclass(frozen=True, slots=True)
class TypingTarget:
    key: str
    channel_id: UUID | None
    conversation_id: UUID | None
    recipients: frozenset[UUID]


class TypingService:
    def __init__(self, session: AsyncSession, redis: RedisAdapter, settings: Settings) -> None:
        self.session = session
        self.redis = redis
        self.settings = settings

    async def target(
        self,
        context: AuthContext,
        *,
        channel_id: UUID | None,
        conversation_id: UUID | None,
    ) -> TypingTarget:
        service = MessageService(self.session, self.settings)
        if channel_id is not None and conversation_id is None:
            scope = await service.channel_scope(context.user.id, channel_id, interactive=True)
        elif conversation_id is not None and channel_id is None:
            scope = await service.direct_scope(context.user.id, conversation_id, interactive=True)
        else:
            raise ValueError("exactly one typing target is required")
        return TypingTarget(
            key=scope.key,
            channel_id=scope.channel_id,
            conversation_id=scope.conversation_id,
            recipients=frozenset(set(scope.recipients) - {context.user.id}),
        )

    async def start(self, context: AuthContext, target: TypingTarget) -> bool:
        throttle_key = (
            f"orbitchat:typing-throttle:{context.user.id}:{context.session.id}:{target.key}"
        )
        allowed = await self.redis.set_if_absent(
            throttle_key, "1", self.settings.typing_throttle_seconds
        )
        if not allowed:
            return False
        now = datetime.now(UTC)
        await publish_ephemeral_event(
            self.redis,
            recipient_user_ids=set(target.recipients),
            event_type="typing.started",
            occurred_at=now,
            data={
                "user_id": str(context.user.id),
                "channel_id": str(target.channel_id) if target.channel_id is not None else None,
                "conversation_id": (
                    str(target.conversation_id) if target.conversation_id is not None else None
                ),
                "expires_at": (
                    now + timedelta(seconds=self.settings.typing_timeout_seconds)
                ).isoformat(),
            },
        )
        return True

    async def stop(self, context: AuthContext, target: TypingTarget) -> None:
        await publish_ephemeral_event(
            self.redis,
            recipient_user_ids=set(target.recipients),
            event_type="typing.stopped",
            data={
                "user_id": str(context.user.id),
                "channel_id": str(target.channel_id) if target.channel_id is not None else None,
                "conversation_id": (
                    str(target.conversation_id) if target.conversation_id is not None else None
                ),
            },
        )
