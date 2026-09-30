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
PUBLIC_HOST = "ghostdrive.zapto.org"


@dataclass(frozen=True, slots=True)
class HostPortReservation:
    owner: str
    protocol: Transport
    start: int
    end: int

    def __post_init__(self) -> None:
        if not self.owner or self.protocol not in {"tcp", "udp"}:
            raise ValueError("host reservations require an owner and supported protocol")
        if not 1 <= self.start <= self.end <= 65535:
            raise ValueError("invalid host port reservation range")

    def overlaps(self, protocol: Transport, port: int) -> bool:
        return self.protocol == protocol and self.start <= port <= self.end


HOST_PORT_RESERVATIONS = (
    HostPortReservation("matrix-caddy-1", "tcp", 80, 80),
    HostPortReservation("matrix-caddy-1", "tcp", 443, 443),
    HostPortReservation("n8n-serwer-caddy-1", "tcp", 8443, 8443),
    HostPortReservation("matrix-caddy-1", "tcp", 8448, 8448),
    HostPortReservation("matrix-livekit-1", "tcp", 7881, 7881),
    HostPortReservation("matrix-caddy-1", "tcp", 9443, 9444),
    HostPortReservation("Technolutions WordPress", "tcp", 9445, 9445),
    HostPortReservation("matrix-caddy-1", "tcp", 9446, 9446),
    HostPortReservation("coturn", "tcp", 3478, 3478),
    HostPortReservation("coturn", "udp", 3478, 3478),
    HostPortReservation("coturn", "udp", 49160, 49259),
    HostPortReservation("matrix-livekit-1", "udp", 50000, 50100),
)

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
    requires_new_host_port: bool = True

    def __post_init__(self) -> None:
        if not self.name or not self.purpose:
            raise ValueError("port entries require a name and purpose")
        if self.protocol not in {"tcp", "udp"}:
            raise ValueError(f"unsupported transport: {self.protocol}")
        if type(self.internal_port) is not int or not 1 <= self.internal_port <= 65535:
            raise ValueError(f"invalid internal port: {self.internal_port}")
        if self.exposure == "docker-published" and self.internal_port in FORBIDDEN_INTERNAL_PORTS:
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
            "requiresNewHostPort": values["requires_new_host_port"],
        }


@dataclass(frozen=True, slots=True)
class PortAssignments:
    livekit_signaling_tls_port: int = 9447
    livekit_rtc_tcp_port: int = 7883
    livekit_rtc_udp_mux_port: int = 7882

    def __post_init__(self) -> None:
        validate_available_port("tcp", self.livekit_signaling_tls_port)
        validate_available_port("tcp", self.livekit_rtc_tcp_port)
        validate_available_port("udp", self.livekit_rtc_udp_mux_port)


def validate_available_port(
    protocol: Transport,
    port: int | None,
    reservations: tuple[HostPortReservation, ...] = HOST_PORT_RESERVATIONS,
) -> None:
    if type(port) is not int or not 1 <= port <= 65535:
        raise ValueError(f"invalid {protocol.upper()} host port: {port}")
    if port in FORBIDDEN_EXTERNAL_PORTS:
        raise ValueError(f"forbidden public port: {port}")
    for reservation in reservations:
        if reservation.overlaps(protocol, port):
            raise ValueError(
                f"host port conflict: {reservation.owner} owns {protocol.upper()}/{port}"
            )


def validate_port_plan(
    entries: tuple[PortEntry, ...],
    reservations: tuple[HostPortReservation, ...] = HOST_PORT_RESERVATIONS,
) -> None:
    seen: set[tuple[Transport, int]] = set()
    for entry in entries:
        key = (entry.protocol, entry.external_port)
        if key in seen:
            raise ValueError(f"duplicate public mapping: {entry.protocol}/{entry.external_port}")
        seen.add(key)
        if entry.requires_new_host_port:
            validate_available_port(entry.protocol, entry.external_port, reservations)
        elif entry.exposure != "caddy" or not any(
            item.owner == "matrix-caddy-1" and item.overlaps(entry.protocol, entry.external_port)
            for item in reservations
        ):
            raise ValueError(
                f"existing Caddy listener is not reserved: {entry.protocol.upper()}/"
                f"{entry.external_port}"
            )


def build_inventory(assignments: PortAssignments) -> tuple[PortEntry, ...]:
    entries = [
        PortEntry(
            "core-https",
            "tcp",
            443,
            443,
            "Existing matrix-caddy-1 listener for OrbitChat REST, realtime, and downloads",
            True,
            "caddy",
            False,
        ),
        PortEntry(
            "livekit-signaling-tls",
            "tcp",
            7880,
            assignments.livekit_signaling_tls_port,
            "New matrix-caddy-1 TLS listener for LiveKit signaling",
            True,
            "caddy",
            True,
        ),
        PortEntry(
            "storage-s3-tls",
            "tcp",
            9000,
            9443,
            "Host-verified existing matrix-caddy-1 TLS listener for MinIO S3; no console route",
            True,
            "caddy",
            False,
        ),
        PortEntry(
            "livekit-tcp-fallback",
            "tcp",
            assignments.livekit_rtc_tcp_port,
            assignments.livekit_rtc_tcp_port,
            "Host-verified LiveKit WebRTC TCP fallback; never use Matrix 7881",
            True,
            "docker-published",
        ),
        PortEntry(
            "livekit-udp-mux",
            "udp",
            assignments.livekit_rtc_udp_mux_port,
            assignments.livekit_rtc_udp_mux_port,
            "Host-verified LiveKit single-port WebRTC UDP mux",
            True,
            "docker-published",
        ),
    ]
    inventory = tuple(entries)
    validate_port_plan(inventory)
    return inventory


STATIC_PORT_ASSIGNMENTS = PortAssignments()
STATIC_PORT_PLAN: tuple[PortEntry, ...] = build_inventory(STATIC_PORT_ASSIGNMENTS)
