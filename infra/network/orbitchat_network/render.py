from __future__ import annotations

import yaml

from orbitchat_network.inventory import (
    INTERNAL_SERVICE_PORTS,
    STATIC_PORT_PLAN,
    PortEntry,
    validate_port_plan,
)

PUBLIC_HOST = "ghostdrive.zapto.org"
LIVEKIT_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["livekit_signaling"]
MINIO_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["minio_s3"]
API_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["api"]


def _entry(inventory: tuple[PortEntry, ...], name: str) -> PortEntry:
    matches = [entry for entry in inventory if entry.name == name]
    if len(matches) != 1:
        raise ValueError(f"inventory must contain exactly one {name!r} entry")
    return matches[0]


def livekit_config(inventory: tuple[PortEntry, ...] = STATIC_PORT_PLAN) -> dict[str, object]:
    validate_port_plan(inventory)
    return {
        "port": LIVEKIT_INTERNAL_PORT,
        "log_level": "info",
        "rtc": {
            "tcp_port": _entry(inventory, "livekit-tcp-fallback").internal_port,
            "udp_port": _entry(inventory, "livekit-udp-mux").internal_port,
            "use_external_ip": True,
        },
        "redis": {"address": "redis:6379"},
        "turn": {"enabled": False},
    }


def render_livekit_yaml(inventory: tuple[PortEntry, ...] = STATIC_PORT_PLAN) -> str:
    return yaml.safe_dump(livekit_config(inventory), sort_keys=False)


def render_caddy_fragment(inventory: tuple[PortEntry, ...] = STATIC_PORT_PLAN) -> str:
    validate_port_plan(inventory)
    return (
        "(orbitchat_api) {\n"
        "\thandle /api/* {\n"
        "\t\treverse_proxy http://orbitchat-api:8000\n"
        "\t}\n"
        "}\n\n"
        "(orbitchat_livekit) {\n"
        "\treverse_proxy http://orbitchat-livekit:7880\n"
        "}\n\n"
        "(orbitchat_storage) {\n"
        "\treverse_proxy http://orbitchat-minio:9000\n"
        "}\n\n"
        f"https://{PUBLIC_HOST}:9447 {{\n"
        "\timport orbitchat_livekit\n"
        "}\n\n"
        f"https://{PUBLIC_HOST}:9443 {{\n"
        "\timport orbitchat_storage\n"
        "}\n"
    )
