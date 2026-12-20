from __future__ import annotations

import asyncio
import json
import logging
from typing import Any, cast
from uuid import UUID

from google.auth.transport.requests import AuthorizedSession
from google.oauth2 import service_account
from sqlalchemy import delete, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.config import Settings
from orbitchat.db.models import PushSubscription
from orbitchat.realtime.schemas import RealtimeEvent

logger = logging.getLogger(__name__)
_SCOPE = "https://www.googleapis.com/auth/firebase.messaging"


class FirebasePush:
    """Best-effort FCM sender. Missing credentials deliberately disables push."""

    def __init__(self, settings: Settings) -> None:
        self.project_id = settings.fcm_project_id
        self._session: AuthorizedSession | None = None
        raw = settings.fcm_service_account_json
        if self.project_id and raw:
            try:
                info = json.loads(raw.get_secret_value())
                credentials = service_account.Credentials.from_service_account_info(
                    info, scopes=[_SCOPE]
                )
                self._session = AuthorizedSession(credentials)
            except (ValueError, TypeError, KeyError):
                logger.exception("fcm_credentials_invalid")

    @property
    def enabled(self) -> bool:
        return bool(self.project_id and self._session)

    async def deliver(self, session: AsyncSession, recipient: UUID, event: RealtimeEvent) -> None:
        if not self.enabled or event.type != "message.created":
            return
        raw_message = event.data.get("message")
        if not isinstance(raw_message, dict):
            return
        message = cast(dict[str, Any], raw_message)
        if message.get("author_id") == str(recipient):
            return
        body = str(message.get("content") or "").replace("\x00", " ").strip()
        if not body:
            attachments = message.get("attachments")
            body = "Photo" if isinstance(attachments, list) and attachments else "New message"
        body = " ".join(body.split())[:240]
        conversation = str(message.get("direct_conversation_id") or "")
        message_id = str(message.get("id") or "")
        rows = list(
            (
                await session.scalars(
                    select(PushSubscription).where(PushSubscription.user_id == recipient)
                )
            ).all()
        )
        for subscription in rows:
            ok = await asyncio.to_thread(
                self._send, subscription.token, conversation, message_id, body
            )
            if ok is False:
                await session.execute(
                    delete(PushSubscription).where(PushSubscription.id == subscription.id)
                )

    def _send(self, token: str, conversation: str, message_id: str, body: str) -> bool | None:
        if self._session is None or self.project_id is None:
            return None
        payload: dict[str, Any] = {
            "message": {
                "token": token,
                "notification": {"title": "Flint", "body": body},
                "data": {"conversation_id": conversation, "message_id": message_id, "body": body},
                "android": {
                    "priority": "HIGH",
                    "notification": {
                        "channel_id": "flint_messages",
                        "visibility": "PRIVATE",
                    },
                },
            }
        }
        url = f"https://fcm.googleapis.com/v1/projects/{self.project_id}/messages:send"
        try:
            response = self._session.post(url, json=payload, timeout=8)
            if response.status_code in (200, 201):
                return True
            if response.status_code == 404 or (
                response.status_code == 400 and "UNREGISTERED" in response.text
            ):
                return False
            logger.warning(
                "fcm_send_failed status=%s body=%s", response.status_code, response.text[:240]
            )
        except Exception:
            logger.exception("fcm_send_error")
        return None
