from __future__ import annotations

from collections.abc import Mapping

import yaml

from orbitchat_network.inventory import INTERNAL_SERVICE_PORTS, PORT_INVENTORY, PortEntry

PUBLIC_HOST = "ghostdrive.zapto.org"
LIVEKIT_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["livekit_signaling"]
MINIO_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["minio_s3"]
API_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["api"]


def _entry(inventory: tuple[PortEntry, ...], name: str) -> PortEntry:
    matches = [entry for entry in inventory if entry.name == name]
    if len(matches) != 1:
        raise ValueError(f"inventory must contain exactly one {name!r} entry")
    return matches[0]


def render_compose_env(inventory: tuple[PortEntry, ...] = PORT_INVENTORY) -> str:
    relay_ports = [
        entry.internal_port for entry in inventory if entry.name.startswith("livekit-turn-relay-")
    ]
    if not relay_ports or relay_ports != list(range(min(relay_ports), max(relay_ports) + 1)):
        raise ValueError("LiveKit TURN relay inventory must be a contiguous port range")
    values: Mapping[str, int | str] = {
        "ORBITCHAT_SERVER_ENV_FILE": "/etc/orbitchat/production.env",
        "ORBITCHAT_NETWORK_EXTERNAL_HOST": PUBLIC_HOST,
        "ORBITCHAT_API_LOOPBACK_PORT": API_INTERNAL_PORT,
        "ORBITCHAT_LIVEKIT_SIGNALING_LOOPBACK_PORT": LIVEKIT_INTERNAL_PORT,
        "ORBITCHAT_MINIO_S3_LOOPBACK_PORT": MINIO_INTERNAL_PORT,
        "ORBITCHAT_LIVEKIT_CONFIG_PATH": "/etc/orbitchat/livekit.yaml",
        "ORBITCHAT_CADDY_API_PORT": _entry(inventory, "core-https").external_port,
        "ORBITCHAT_CADDY_LIVEKIT_TLS_PORT": _entry(
            inventory, "livekit-signaling-tls"
        ).external_port,
        "ORBITCHAT_CADDY_STORAGE_TLS_PORT": _entry(inventory, "storage-s3-tls").external_port,
        "ORBITCHAT_LIVEKIT_TCP_FALLBACK_PORT": _entry(
            inventory, "livekit-tcp-fallback"
        ).internal_port,
        "ORBITCHAT_LIVEKIT_UDP_MUX_PORT": _entry(inventory, "livekit-udp-mux").internal_port,
        "ORBITCHAT_LIVEKIT_TURN_UDP_PORT": _entry(inventory, "livekit-turn-udp").internal_port,
        "ORBITCHAT_LIVEKIT_TURN_TLS_PORT": _entry(inventory, "livekit-turn-tls").internal_port,
        "ORBITCHAT_LIVEKIT_TURN_RELAY_START": min(relay_ports),
        "ORBITCHAT_LIVEKIT_TURN_RELAY_END": max(relay_ports),
    }
    return "".join(f"{key}={value}\n" for key, value in values.items())


def livekit_config(inventory: tuple[PortEntry, ...] = PORT_INVENTORY) -> dict[str, object]:
    relay_ports = [
        entry.internal_port for entry in inventory if entry.name.startswith("livekit-turn-relay-")
    ]
    if not relay_ports or relay_ports != list(range(min(relay_ports), max(relay_ports) + 1)):
        raise ValueError("LiveKit TURN relay inventory must be a contiguous port range")
    return {
        "port": LIVEKIT_INTERNAL_PORT,
        "bind_addresses": ["0.0.0.0"],
        "log_level": "info",
        "rtc": {
            "tcp_port": _entry(inventory, "livekit-tcp-fallback").internal_port,
            "udp_port": _entry(inventory, "livekit-udp-mux").internal_port,
            "use_external_ip": True,
        },
        "redis": {"address": "redis:6379"},
        "turn": {
            "enabled": True,
            "domain": PUBLIC_HOST,
            "udp_port": _entry(inventory, "livekit-turn-udp").internal_port,
            "tls_port": _entry(inventory, "livekit-turn-tls").internal_port,
            "cert_file": "/run/secrets/livekit-turn.crt",
            "key_file": "/run/secrets/livekit-turn.key",
            "min_port": min(relay_ports),
            "max_port": max(relay_ports),
        },
    }


def render_livekit_yaml(inventory: tuple[PortEntry, ...] = PORT_INVENTORY) -> str:
    return yaml.safe_dump(livekit_config(inventory), sort_keys=False)


def render_caddy_fragment(inventory: tuple[PortEntry, ...] = PORT_INVENTORY) -> str:
    livekit_port = _entry(inventory, "livekit-signaling-tls").external_port
    storage_port = _entry(inventory, "storage-s3-tls").external_port
    return (
        "(orbitchat_api) {\n"
        "\thandle /api/* {\n"
        f"\t\treverse_proxy 127.0.0.1:{API_INTERNAL_PORT}\n"
        "\t}\n"
        "}\n\n"
        f"https://{PUBLIC_HOST}:{livekit_port} {{\n"
        f"\treverse_proxy 127.0.0.1:{LIVEKIT_INTERNAL_PORT}\n"
        "}\n\n"
        f"https://{PUBLIC_HOST}:{storage_port} {{\n"
        f"\treverse_proxy 127.0.0.1:{MINIO_INTERNAL_PORT}\n"
        "}\n"
    )
