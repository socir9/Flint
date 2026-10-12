from __future__ import annotations

from dataclasses import dataclass
from uuid import UUID

from orbitchat.db.models import MediaResourceType


@dataclass(frozen=True, slots=True)
class ParsedMediaRoom:
    resource_type: MediaResourceType
    resource_id: UUID
    server_id: UUID | None = None
    call_id: UUID | None = None


@dataclass(frozen=True, slots=True)
class ParsedParticipantIdentity:
    user_id: UUID
    session_id: UUID


def voice_channel_room(server_id: UUID, channel_id: UUID) -> str:
    return f"oc_v1_vc_{server_id.hex}_{channel_id.hex}"


def direct_call_room(conversation_id: UUID, call_id: UUID | None = None) -> str:
    base = f"oc_v1_dm_{conversation_id.hex}"
    return f"{base}_{call_id.hex}" if call_id is not None else base


def participant_identity(user_id: UUID, session_id: UUID) -> str:
    return f"oc_u_{user_id.hex}_s_{session_id.hex}"


def parse_media_room(value: str) -> ParsedMediaRoom:
    parts = value.split("_")
    try:
        if len(parts) == 5 and parts[:3] == ["oc", "v1", "vc"]:
            server_id = _uuid_hex(parts[3])
            channel_id = _uuid_hex(parts[4])
            return ParsedMediaRoom(MediaResourceType.VOICE_CHANNEL, channel_id, server_id)
        if len(parts) == 4 and parts[:3] == ["oc", "v1", "dm"]:
            return ParsedMediaRoom(MediaResourceType.DIRECT_CALL, _uuid_hex(parts[3]))
        if len(parts) == 5 and parts[:3] == ["oc", "v1", "dm"]:
            return ParsedMediaRoom(
                MediaResourceType.DIRECT_CALL, _uuid_hex(parts[3]), call_id=_uuid_hex(parts[4])
            )
    except ValueError as exc:
        raise ValueError("invalid OrbitChat media room") from exc
    raise ValueError("invalid OrbitChat media room")


def parse_participant_identity(value: str) -> ParsedParticipantIdentity:
    parts = value.split("_")
    if len(parts) != 5 or parts[0] != "oc" or parts[1] != "u" or parts[3] != "s":
        raise ValueError("invalid OrbitChat participant identity")
    try:
        return ParsedParticipantIdentity(_uuid_hex(parts[2]), _uuid_hex(parts[4]))
    except ValueError as exc:
        raise ValueError("invalid OrbitChat participant identity") from exc


def _uuid_hex(value: str) -> UUID:
    if len(value) != 32 or value.casefold() != value:
        raise ValueError("UUID must be lowercase canonical hex")
    return UUID(hex=value)
