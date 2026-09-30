from __future__ import annotations

from collections.abc import Mapping

import yaml

from orbitchat_network.inventory import INTERNAL_SERVICE_PORTS, PortEntry

PUBLIC_HOST = "ghostdrive.zapto.org"
LIVEKIT_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["livekit_signaling"]
MINIO_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["minio_s3"]
API_INTERNAL_PORT = INTERNAL_SERVICE_PORTS["api"]


def _entry(inventory: tuple[PortEntry, ...], name: str) -> PortEntry:
    matches = [entry for entry in inventory if entry.name == name]
    if len(matches) != 1:
        raise ValueError(f"inventory must contain exactly one {name!r} entry")
    return matches[0]


def _require_inventory(inventory: tuple[PortEntry, ...]) -> None:
    if not inventory:
        raise ValueError(
            "host-verified port assignments are required before rendering production config"
        )


def render_compose_env(inventory: tuple[PortEntry, ...]) -> str:
    _require_inventory(inventory)
    values: Mapping[str, int | str] = {
        "ORBITCHAT_SERVER_ENV_FILE": "/etc/orbitchat/production.env",
        "ORBITCHAT_NETWORK_EXTERNAL_HOST": PUBLIC_HOST,
        "ORBITCHAT_LIVEKIT_CONFIG_PATH": "/etc/orbitchat/livekit.yaml",
        "ORBITCHAT_CADDY_API_PORT": _entry(inventory, "core-https").external_port,
        "ORBITCHAT_CADDY_LIVEKIT_TLS_PORT": _entry(
            inventory, "livekit-signaling-tls"
        ).external_port,
        "ORBITCHAT_CADDY_STORAGE_TLS_PORT": _entry(inventory, "storage-s3-tls").external_port,
        "ORBITCHAT_LIVEKIT_RTC_TCP_PORT": _entry(inventory, "livekit-tcp-fallback").external_port,
        "ORBITCHAT_LIVEKIT_UDP_MUX_PORT": _entry(inventory, "livekit-udp-mux").external_port,
    }
    return "".join(f"{key}={value}\n" for key, value in values.items())


def livekit_config(inventory: tuple[PortEntry, ...]) -> dict[str, object]:
    _require_inventory(inventory)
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
        "turn": {"enabled": False},
    }


def render_livekit_yaml(inventory: tuple[PortEntry, ...]) -> str:
    return yaml.safe_dump(livekit_config(inventory), sort_keys=False)


def render_caddy_fragment(inventory: tuple[PortEntry, ...]) -> str:
    _require_inventory(inventory)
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
        "https://"
        f"{PUBLIC_HOST}:{{$ORBITCHAT_CADDY_LIVEKIT_TLS_PORT}} {{\n"
        "\timport orbitchat_livekit\n"
        "}\n\n"
        f"https://{PUBLIC_HOST}:9443 {{\n"
        "\timport orbitchat_storage\n"
        "}\n"
    )
