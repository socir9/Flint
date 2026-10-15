from __future__ import annotations

from datetime import timedelta
from typing import NamedTuple

from livekit import api

from orbitchat.config import Settings


class LiveKitWebhookError(ValueError):
    """A LiveKit webhook failed signature, digest, or payload verification."""


class LiveParticipant(NamedTuple):
    room_name: str
    identity: str
    publish_sources: frozenset[str]


class LiveKitAdapter:
    def __init__(self, settings: Settings) -> None:
        self.server_url = str(settings.livekit_url).rstrip("/")
        self.api_key = settings.livekit_api_key
        self.api_secret = settings.livekit_api_secret.get_secret_value()
        self.token_ttl = timedelta(seconds=settings.livekit_token_ttl_seconds)
        verifier = api.TokenVerifier(
            self.api_key,
            self.api_secret,
            leeway=timedelta(seconds=settings.livekit_webhook_clock_skew_seconds),
        )
        self.webhook_receiver = api.WebhookReceiver(verifier)

    async def ping(self) -> None:
        client = api.LiveKitAPI(self.server_url, self.api_key, self.api_secret)
        try:
            await client.room.list_rooms(api.ListRoomsRequest(names=[]))
        except Exception as exc:
            raise ConnectionError("LiveKit server is unavailable") from exc
        finally:
            await client.aclose()

    def issue_participant_token(
        self,
        *,
        room_name: str,
        participant_identity: str,
        participant_name: str,
        publish_sources: list[str],
        attributes: dict[str, str],
    ) -> str:
        grants = api.VideoGrants(
            room_join=True,
            room=room_name,
            can_publish=bool(publish_sources),
            can_subscribe=True,
            can_publish_data=False,
            can_publish_sources=publish_sources,
            can_update_own_metadata=False,
        )
        return (
            api.AccessToken(self.api_key, self.api_secret)
            .with_identity(participant_identity)
            .with_name(participant_name)
            .with_attributes(attributes)
            .with_grants(grants)
            .with_ttl(self.token_ttl)
            .to_jwt()
        )

    async def remove_participant(self, *, room_name: str, participant_identity: str) -> None:
        client = api.LiveKitAPI(self.server_url, self.api_key, self.api_secret)
        try:
            await client.room.remove_participant(
                api.RoomParticipantIdentity(room=room_name, identity=participant_identity)
            )
        except api.TwirpError as exc:
            # The participant or room is already gone, which is the requested outcome.
            if exc.code != api.TwirpErrorCode.NOT_FOUND:
                raise
        finally:
            await client.aclose()

    async def list_room_participants(
        self, *, room_prefix: str
    ) -> list[LiveParticipant | tuple[str, str]]:
        """Return (room, identity) for every live participant in rooms named with the prefix."""
        client = api.LiveKitAPI(self.server_url, self.api_key, self.api_secret)
        try:
            rooms = await client.room.list_rooms(api.ListRoomsRequest(names=[]))
            participants: list[LiveParticipant | tuple[str, str]] = []
            for room in rooms.rooms:
                if not room.name.startswith(room_prefix):
                    continue
                try:
                    listed = await client.room.list_participants(
                        api.ListParticipantsRequest(room=room.name)
                    )
                except api.TwirpError as exc:
                    # The room closed between listing rooms and listing its participants.
                    if exc.code != api.TwirpErrorCode.NOT_FOUND:
                        raise
                    continue
                participants.extend(
                    LiveParticipant(
                        room.name,
                        participant.identity,
                        (
                            frozenset(
                                api.TrackSource.Name(source).lower()
                                for source in participant.permission.can_publish_sources
                            )
                            if participant.permission.can_publish_sources
                            else frozenset(
                                {"microphone", "camera", "screen_share", "screen_share_audio"}
                            )
                        )
                        if participant.permission.can_publish
                        else frozenset(),
                    )
                    for participant in listed.participants
                )
            return participants
        finally:
            await client.aclose()

    def receive_webhook(self, raw_body: str, authorization: str) -> api.WebhookEvent:
        scheme, separator, credentials = authorization.partition(" ")
        token = credentials if separator and scheme.casefold() == "bearer" else authorization
        if not token or (separator and scheme.casefold() != "bearer"):
            raise LiveKitWebhookError("webhook authorization is missing")
        try:
            return self.webhook_receiver.receive(raw_body, token)
        except Exception as exc:
            raise LiveKitWebhookError("webhook verification failed") from exc
