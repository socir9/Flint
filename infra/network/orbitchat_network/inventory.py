from __future__ import annotations

from collections.abc import Mapping
from dataclasses import asdict, dataclass
from os import environ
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
    HostPortReservation("matrix-caddy-1", "tcp", 9443, 9446),
    HostPortReservation("matrix-livekit-1", "udp", 50000, 50100),
)

CADDY_PUBLISHED_TLS_PORTS = frozenset({9443, 9444, 9445, 9446})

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
    network_managed: bool = True

    def __post_init__(self) -> None:
        if not self.name or not self.purpose:
            raise ValueError("port entries require a name and purpose")
        if self.protocol not in {"tcp", "udp"}:
            raise ValueError(f"unsupported transport: {self.protocol}")
        if type(self.internal_port) is not int or not 1 <= self.internal_port <= 65535:
            raise ValueError(f"invalid internal port: {self.internal_port}")
        if self.network_managed and self.internal_port in FORBIDDEN_INTERNAL_PORTS:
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


@dataclass(frozen=True, slots=True)
class PortAssignments:
    livekit_signaling_tls_port: int
    livekit_rtc_tcp_port: int
    livekit_rtc_udp_mux_port: int

    def __post_init__(self) -> None:
        if self.livekit_signaling_tls_port not in CADDY_PUBLISHED_TLS_PORTS:
            validate_managed_port("tcp", self.livekit_signaling_tls_port)
            raise ValueError(
                "LiveKit signaling must use an inspected existing Matrix Caddy TLS listener "
                "from 9443-9446"
            )
        if self.livekit_signaling_tls_port == 9443:
            raise ValueError("LiveKit signaling cannot share the S3 listener port 9443")
        validate_managed_port("tcp", self.livekit_rtc_tcp_port)
        validate_managed_port("udp", self.livekit_rtc_udp_mux_port)

    @classmethod
    def from_env(cls, values: Mapping[str, str] | None = None) -> PortAssignments:
        source = values if values is not None else environ

        def required_port(name: str) -> int:
            raw = source.get(name)
            if raw is None or not raw.strip():
                raise ValueError(f"host-verified port assignment is required: {name}")
            try:
                return int(raw)
            except ValueError as exc:
                raise ValueError(f"{name} must be an integer port") from exc

        turn_keys = (
            "ORBITCHAT_LIVEKIT_TURN_UDP_PORT",
            "ORBITCHAT_LIVEKIT_TURN_TLS_PORT",
            "ORBITCHAT_LIVEKIT_TURN_RELAY_START",
            "ORBITCHAT_LIVEKIT_TURN_RELAY_END",
            "ORBITCHAT_LIVEKIT_TURN_DOMAIN",
        )
        if any(source.get(name, "").strip() for name in turn_keys):
            raise ValueError(
                "TURN_TLS_BLOCKED: TURN is disabled until a dedicated TURN domain, trusted TLS "
                "certificate, and host-verified ports are available"
            )

        return cls(
            livekit_signaling_tls_port=required_port("ORBITCHAT_CADDY_LIVEKIT_TLS_PORT"),
            livekit_rtc_tcp_port=required_port("ORBITCHAT_LIVEKIT_RTC_TCP_PORT"),
            livekit_rtc_udp_mux_port=required_port("ORBITCHAT_LIVEKIT_UDP_MUX_PORT"),
        )


def validate_managed_port(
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


def validate_relay_range(start: int | None, end: int | None) -> None:
    if type(start) is not int or type(end) is not int or not 1 <= start <= end <= 65535:
        raise ValueError("invalid LiveKit TURN relay range")
    if end - start + 1 > MAX_TURN_RELAY_PORTS:
        raise ValueError(f"LiveKit TURN relay range must not exceed {MAX_TURN_RELAY_PORTS} ports")
    for port in range(start, end + 1):
        validate_managed_port("udp", port)


def validate_inventory(
    entries: tuple[PortEntry, ...],
    reservations: tuple[HostPortReservation, ...] = HOST_PORT_RESERVATIONS,
) -> None:
    seen: set[tuple[Transport, int]] = set()
    for entry in entries:
        key = (entry.protocol, entry.external_port)
        if key in seen:
            raise ValueError(f"duplicate public mapping: {entry.protocol}/{entry.external_port}")
        seen.add(key)
        if entry.network_managed:
            validate_managed_port(entry.protocol, entry.external_port, reservations)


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
            "Host-verified existing matrix-caddy-1 TLS listener for LiveKit signaling",
            True,
            "caddy",
            False,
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
    validate_inventory(inventory)
    return inventory


def build_inventory_from_env(
    values: Mapping[str, str] | None = None,
) -> tuple[PortEntry, ...]:
    return build_inventory(PortAssignments.from_env(values))


PORT_INVENTORY: tuple[PortEntry, ...] = ()
