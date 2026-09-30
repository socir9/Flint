from __future__ import annotations

from dataclasses import asdict, dataclass
from typing import Literal

Transport = Literal["tcp", "udp"]
Exposure = Literal["caddy", "docker-published"]

FORBIDDEN_EXTERNAL_PORTS = frozenset(
    {
        22,
        3310,
        5432,
        6379,
        6789,
        7880,
        8000,
        9000,
        9001,
        2375,
        2376,
    }
)
FORBIDDEN_INTERNAL_PORTS = FORBIDDEN_EXTERNAL_PORTS
MAX_TURN_RELAY_PORTS = 100

INTERNAL_SERVICE_PORTS = {
    "api": 8000,
    "livekit_signaling": 7880,
    "postgres": 5432,
    "redis": 6379,
    "minio_s3": 9000,
    "minio_console": 9001,
    "clamav": 3310,
    "metrics": 6789,
}


@dataclass(frozen=True, slots=True)
class PortEntry:
    name: str
    protocol: Transport
    internal_port: int
    external_port: int
    purpose: str
    required: bool
    exposure: Exposure

    def __post_init__(self) -> None:
        if not self.name or not self.purpose:
            raise ValueError("port entries require a name and purpose")
        if self.protocol not in {"tcp", "udp"}:
            raise ValueError(f"unsupported transport: {self.protocol}")
        if type(self.internal_port) is not int or not 1 <= self.internal_port <= 65535:
            raise ValueError(f"invalid internal port: {self.internal_port}")
        if self.internal_port in FORBIDDEN_INTERNAL_PORTS:
            raise ValueError(f"forbidden internal port: {self.internal_port}")
        if type(self.external_port) is not int or not 1 <= self.external_port <= 65535:
            raise ValueError(f"invalid external port: {self.external_port}")
        if self.external_port in FORBIDDEN_EXTERNAL_PORTS:
            raise ValueError(f"forbidden public port: {self.external_port}")

    def as_contract(self) -> dict[str, str | int | bool]:
        values = asdict(self)
        return {
            "name": values["name"],
            "protocol": values["protocol"],
            "internalPort": values["internal_port"],
            "externalPort": values["external_port"],
            "purpose": values["purpose"],
            "required": values["required"],
            "exposure": values["exposure"],
        }


def validate_inventory(entries: tuple[PortEntry, ...]) -> None:
    seen: set[tuple[Transport, int]] = set()
    for entry in entries:
        key = (entry.protocol, entry.external_port)
        if key in seen:
            raise ValueError(f"duplicate public mapping: {entry.protocol}/{entry.external_port}")
        seen.add(key)


def build_inventory(
    *, turn_relay_start: int = 50000, turn_relay_end: int = 50099
) -> tuple[PortEntry, ...]:
    if (
        type(turn_relay_start) is not int
        or type(turn_relay_end) is not int
        or not 1 <= turn_relay_start <= turn_relay_end <= 65535
    ):
        raise ValueError("invalid LiveKit TURN relay range")
    if turn_relay_end - turn_relay_start + 1 > MAX_TURN_RELAY_PORTS:
        raise ValueError(f"LiveKit TURN relay range must not exceed {MAX_TURN_RELAY_PORTS} ports")

    entries = [
        PortEntry(
            "core-https",
            "tcp",
            443,
            443,
            "Existing Caddy listener for OrbitChat REST, realtime, and downloads",
            True,
            "caddy",
        ),
        PortEntry(
            "livekit-signaling-tls",
            "tcp",
            8443,
            8443,
            "Caddy TLS listener for LiveKit WebSocket signaling",
            True,
            "caddy",
        ),
        PortEntry(
            "storage-s3-tls",
            "tcp",
            9443,
            9443,
            "Caddy TLS listener for MinIO S3; no console route",
            True,
            "caddy",
        ),
        PortEntry(
            "livekit-tcp-fallback",
            "tcp",
            7881,
            7881,
            "LiveKit WebRTC TCP fallback",
            True,
            "docker-published",
        ),
        PortEntry(
            "livekit-udp-mux",
            "udp",
            7882,
            7882,
            "LiveKit WebRTC UDP mux",
            True,
            "docker-published",
        ),
        PortEntry(
            "livekit-turn-udp",
            "udp",
            3478,
            3478,
            "LiveKit TURN over UDP listener",
            True,
            "docker-published",
        ),
        PortEntry(
            "livekit-turn-tls",
            "tcp",
            5349,
            5349,
            "LiveKit TURN over TLS listener",
            True,
            "docker-published",
        ),
    ]
    entries.extend(
        PortEntry(
            f"livekit-turn-relay-{port}",
            "udp",
            port,
            port,
            "LiveKit TURN relay allocation",
            True,
            "docker-published",
        )
        for port in range(turn_relay_start, turn_relay_end + 1)
    )
    inventory = tuple(entries)
    validate_inventory(inventory)
    return inventory


PORT_INVENTORY = build_inventory()
