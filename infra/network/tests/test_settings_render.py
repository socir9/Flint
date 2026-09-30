from __future__ import annotations

from pathlib import Path

import pytest
import yaml

from orbitchat_network.inventory import PORT_INVENTORY, build_inventory
from orbitchat_network.render import (
    livekit_config,
    render_caddy_fragment,
    render_compose_env,
    render_livekit_yaml,
)
from orbitchat_network.settings import NetworkSettings


def test_network_settings_are_opt_in_and_use_a_finite_lease() -> None:
    settings = NetworkSettings.from_env({})

    assert settings.automap_enabled is False
    assert settings.automap_required is False
    assert settings.firewall_managed is False
    assert settings.automap_protocol == "auto"
    assert settings.lease_seconds == 900


@pytest.mark.parametrize("value", ["maybe", "2", "enabled"])
def test_invalid_boolean_environment_values_are_rejected(value: str) -> None:
    with pytest.raises(ValueError, match="must be a boolean"):
        NetworkSettings.from_env({"ORBITCHAT_NETWORK_AUTOMAP_ENABLED": value})


def test_required_or_firewall_settings_cannot_be_enabled_while_automap_is_off() -> None:
    with pytest.raises(ValueError, match="required automapping"):
        NetworkSettings(automap_required=True)
    with pytest.raises(ValueError, match="managed firewall rules"):
        NetworkSettings(firewall_managed=True)


@pytest.mark.parametrize("seconds", [0, 119, 86401])
def test_mapping_lease_is_bounded_and_finite(seconds: int) -> None:
    with pytest.raises(ValueError, match="lease must be between"):
        NetworkSettings(lease_seconds=seconds)


def test_rendered_livekit_config_matches_typed_inventory() -> None:
    config = yaml.safe_load(render_livekit_yaml())
    typed = livekit_config()
    relay_ports = [
        entry.internal_port
        for entry in PORT_INVENTORY
        if entry.name.startswith("livekit-turn-relay-")
    ]

    assert config == typed
    assert config["rtc"]["udp_port"] == 7882
    assert "port_range_start" not in config["rtc"]
    assert config["turn"]["min_port"] == min(relay_ports)
    assert config["turn"]["max_port"] == max(relay_ports)
    assert config["turn"]["domain"] == "ghostdrive.zapto.org"


def test_compose_environment_is_derived_from_inventory() -> None:
    rendered = render_compose_env()
    env = dict(line.split("=", 1) for line in rendered.splitlines())

    assert env["ORBITCHAT_CADDY_API_PORT"] == "443"
    assert env["ORBITCHAT_CADDY_LIVEKIT_TLS_PORT"] == "8443"
    assert env["ORBITCHAT_CADDY_STORAGE_TLS_PORT"] == "9443"
    assert env["ORBITCHAT_LIVEKIT_TURN_RELAY_START"] == "50000"
    assert env["ORBITCHAT_LIVEKIT_TURN_RELAY_END"] == "50099"
    generated_example = Path("../../deploy/network.env.example").read_text(encoding="utf-8")
    assert generated_example.split("\n", 1)[1].rstrip("\n") == rendered.rstrip("\n")


def test_caddy_fragment_preserves_existing_site_and_proxies_websockets_without_prefix() -> None:
    fragment = render_caddy_fragment()

    assert "(orbitchat_api)" in fragment
    assert "handle /api/*" in fragment
    assert "reverse_proxy 127.0.0.1:8000" in fragment
    assert "https://ghostdrive.zapto.org:8443" in fragment
    assert "reverse_proxy 127.0.0.1:7880" in fragment
    assert "https://ghostdrive.zapto.org:9443" in fragment
    assert "reverse_proxy 127.0.0.1:9000" in fragment
    assert "/livekit" not in fragment
    checked_in_fragment = Path("../caddy/orbitchat.caddy").read_text(encoding="utf-8")
    assert fragment.rstrip("\n") == checked_in_fragment.rstrip("\n")


def test_port_range_collision_is_rejected_when_composing_livekit_config() -> None:
    with pytest.raises(ValueError, match="duplicate public mapping"):
        build_inventory(turn_relay_start=7882, turn_relay_end=7882)
