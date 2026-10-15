from datetime import UTC, datetime, timedelta
from typing import Literal
from uuid import UUID

from pydantic import BaseModel, ConfigDict
from sqlalchemy import or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    DirectCall,
    DirectConversation,
    DirectConversationParticipant,
    UserBlock,
)
from orbitchat.messages.service import MessageService
from orbitchat.moderation.evictions import schedule_direct_media_evictions
from orbitchat.realtime.outbox import enqueue_events

CallState = Literal["ringing", "accepted", "declined", "ended", "expired"]


class DirectCallCommand(BaseModel):
    model_config = ConfigDict(extra="forbid")
    call_id: UUID
    action: Literal["start", "accept", "decline", "end"]


class DirectCallResponse(BaseModel):
    model_config = ConfigDict(from_attributes=True)
    conversation_id: UUID
    call_id: UUID
    caller_id: UUID
    state: CallState
    expires_at: datetime


class DirectCallsResponse(BaseModel):
    items: list[DirectCallResponse]


class DirectCallService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def list(self, user_id: UUID) -> DirectCallsResponse:
        calls = (
            await self.session.scalars(
                select(DirectCall)
                .join(
                    DirectConversationParticipant,
                    DirectConversationParticipant.conversation_id == DirectCall.conversation_id,
                )
                .where(DirectConversationParticipant.user_id == user_id)
            )
        ).all()
        participants: dict[UUID, set[UUID]] = {call.conversation_id: set() for call in calls}
        if participants:
            for conversation, participant in (
                await self.session.execute(
                    select(
                        DirectConversationParticipant.conversation_id,
                        DirectConversationParticipant.user_id,
                    ).where(DirectConversationParticipant.conversation_id.in_(participants))
                )
            ).all():
                participants[conversation].add(participant)
        # Direct conversations contain exactly two participants. Either block
        # direction hides calls, without taking user-row locks during a list.
        blocked: set[UUID] = set()
        if participants:
            blocked = {
                blocked_id if blocker_id == user_id else blocker_id
                for blocker_id, blocked_id in (
                    await self.session.execute(
                        select(UserBlock.blocker_id, UserBlock.blocked_id).where(
                            or_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == user_id)
                        )
                    )
                ).all()
            }
        result: list[DirectCallResponse] = []
        for call in calls:
            if participants[call.conversation_id] & blocked:
                continue
            response = DirectCallResponse.model_validate(call)
            if response.expires_at <= datetime.now(UTC) and response.state in (
                "ringing",
                "accepted",
            ):
                response.state = "expired"
            result.append(response)
        return DirectCallsResponse(items=result)

    async def command(
        self, user_id: UUID, conversation_id: UUID, command: DirectCallCommand
    ) -> DirectCallResponse:
        scope = await MessageService(self.session, self.settings).direct_scope(
            user_id, conversation_id, interactive=True
        )
        # Serialize starts and actions on the existing conversation, including the first invitation.
        await self.session.scalar(
            select(DirectConversation)
            .where(DirectConversation.id == conversation_id)
            .with_for_update()
        )
        call = await self.session.get(DirectCall, conversation_id, populate_existing=True)
        now = datetime.now(UTC)
        if command.action == "start":
            if call and call.call_id == command.call_id:
                if call.caller_id != user_id:
                    raise ApiError(
                        403, "call_action_denied", "Only the caller can start this invitation"
                    )
                return DirectCallResponse.model_validate(call)
            if call and call.state in ("ringing", "accepted") and call.expires_at > now:
                raise ApiError(409, "call_busy", "This conversation already has an active call")
            if call is None:
                call = DirectCall(conversation_id=conversation_id)
                self.session.add(call)
            call.call_id, call.caller_id = command.call_id, user_id
            call.state, call.expires_at = "ringing", now + timedelta(seconds=90)
        else:
            if call is None or call.call_id != command.call_id or call.expires_at <= now:
                raise ApiError(409, "call_unavailable", "This call is no longer available")
            if command.action in ("accept", "decline") and call.caller_id == user_id:
                raise ApiError(403, "call_action_denied", "Only the recipient can answer this call")
            target = {"accept": "accepted", "decline": "declined", "end": "ended"}[command.action]
            if call.state == target:
                return DirectCallResponse.model_validate(call)
            if call.state not in ("ringing", "accepted") or (
                command.action == "decline" and call.state != "ringing"
            ):
                raise ApiError(409, "call_unavailable", "This call is no longer available")
            call.state = target
            if target == "accepted":
                call.expires_at = now + timedelta(hours=24)
        response = DirectCallResponse.model_validate(call)
        if call.state in ("ended", "declined"):
            await schedule_direct_media_evictions(
                self.session, conversation_id=conversation_id, now=now
            )
        await enqueue_events(
            self.session,
            recipient_user_ids=set(scope.recipients),
            event_type="call.state_changed",
            occurred_at=now,
            data={
                "resource_type": "direct_call",
                "conversation_id": str(conversation_id),
                "call": response.model_dump(mode="json"),
            },
        )
        await self.session.commit()
        return response
