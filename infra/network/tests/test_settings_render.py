from __future__ import annotations

from pathlib import Path

import pytest
import yaml

from orbitchat_network.inventory import PortAssignments, build_inventory
from orbitchat_network.render import (
    livekit_config,
    render_caddy_fragment,
    render_compose_env,
    render_livekit_yaml,
)
from orbitchat_network.settings import NetworkSettings

TEST_INVENTORY = build_inventory(
    PortAssignments(
        livekit_signaling_tls_port=9444,
        livekit_rtc_tcp_port=62001,
        livekit_rtc_udp_mux_port=62002,
    )
)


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
    config = yaml.safe_load(render_livekit_yaml(TEST_INVENTORY))
    typed = livekit_config(TEST_INVENTORY)

    assert config == typed
    assert config["rtc"]["tcp_port"] == 62001
    assert config["rtc"]["udp_port"] == 62002
    assert "port_range_start" not in config["rtc"]
    assert config["turn"] == {"enabled": False}


def test_compose_environment_is_derived_from_inventory() -> None:
    rendered = render_compose_env(TEST_INVENTORY)
    env = dict(line.split("=", 1) for line in rendered.splitlines())

    assert env["ORBITCHAT_CADDY_API_PORT"] == "443"
    assert env["ORBITCHAT_CADDY_LIVEKIT_TLS_PORT"] == "9444"
    assert env["ORBITCHAT_CADDY_STORAGE_TLS_PORT"] == "9443"
    assert env["ORBITCHAT_LIVEKIT_RTC_TCP_PORT"] == "62001"
    assert env["ORBITCHAT_LIVEKIT_UDP_MUX_PORT"] == "62002"
    assert "ORBITCHAT_LIVEKIT_TURN_RELAY_START" not in env
    example = Path("../../deploy/network.env.example").read_text(encoding="utf-8")
    assert "ORBITCHAT_CADDY_LIVEKIT_TLS_PORT=" in example
    assert "ORBITCHAT_LIVEKIT_RTC_TCP_PORT=" in example
    assert "ORBITCHAT_LIVEKIT_UDP_MUX_PORT=" in example


def test_caddy_fragment_preserves_existing_site_and_proxies_websockets_without_prefix() -> None:
    fragment = render_caddy_fragment(TEST_INVENTORY)

    assert "(orbitchat_api)" in fragment
    assert "handle /api/*" in fragment
    assert "reverse_proxy http://orbitchat-api:8000" in fragment
    assert "{$ORBITCHAT_CADDY_LIVEKIT_TLS_PORT}" in fragment
    assert "reverse_proxy http://orbitchat-livekit:7880" in fragment
    assert "https://ghostdrive.zapto.org:9443" in fragment
    assert "reverse_proxy http://orbitchat-minio:9000" in fragment
    assert "/livekit" not in fragment
    assert "127.0.0.1" not in fragment
    checked_in_fragment = Path("../caddy/orbitchat.caddy").read_text(encoding="utf-8")
    assert fragment.rstrip("\n") == checked_in_fragment.rstrip("\n")


def test_livekit_tcp_cannot_claim_existing_matrix_caddy_tls_slot() -> None:
    with pytest.raises(ValueError, match="matrix-caddy-1 owns TCP/9444"):
        build_inventory(
            PortAssignments(
                livekit_signaling_tls_port=9444,
                livekit_rtc_tcp_port=9444,
                livekit_rtc_udp_mux_port=62002,
            )
        )


def test_fake_matrix_n8n_port_fixture_does_not_overlap_orbitchat_rtc_ports() -> None:
    fixture = yaml.safe_load(
        Path("tests/fixtures/matrix-port-conflicts.yaml").read_text(encoding="utf-8")
    )
    foreign_ports: set[tuple[str, int]] = set()

    for service in fixture["services"].values():
        for binding in service["ports"]:
            published = str(binding["published"])
            first, separator, last = published.partition("-")
            start = int(first)
            end = int(last) if separator else start
            foreign_ports.update((binding["protocol"], port) for port in range(start, end + 1))

    managed_ports = {
        (entry.protocol, entry.external_port) for entry in TEST_INVENTORY if entry.network_managed
    }
    assert {("tcp", 8443), ("tcp", 7881), ("udp", 50000), ("udp", 50100)} <= foreign_ports
    assert managed_ports == {("tcp", 62001), ("udp", 62002)}
    assert managed_ports.isdisjoint(foreign_ports)
    assert (
        next(
            entry for entry in TEST_INVENTORY if entry.name == "livekit-signaling-tls"
        ).network_managed
        is False
    )

    compose = yaml.safe_load(
        Path("../../compose.production.example.yaml").read_text(encoding="utf-8")
    )
    livekit_ports = compose["services"]["livekit"]["ports"]
    assert len(livekit_ports) == 2
    assert "ORBITCHAT_LIVEKIT_RTC_TCP_PORT" in livekit_ports[0]
    assert "ORBITCHAT_LIVEKIT_UDP_MUX_PORT" in livekit_ports[1]


def test_production_compose_uses_shared_proxy_aliases_without_publishing_private_apis() -> None:
    compose = yaml.safe_load(
        Path("../../compose.production.example.yaml").read_text(encoding="utf-8")
    )
    services = compose["services"]

    assert "ports" not in services["api"]
    assert "ports" not in services["minio"]
    assert 9001 not in services["minio"].get("ports", [])
    assert services["minio"]["environment"]["MINIO_BROWSER"] == "off"
    assert services["api"]["networks"]["orbitchat_proxy"]["aliases"] == ["orbitchat-api"]
    assert services["livekit"]["networks"]["orbitchat_proxy"]["aliases"] == ["orbitchat-livekit"]
    assert services["minio"]["networks"]["orbitchat_proxy"]["aliases"] == ["orbitchat-minio"]
    assert compose["networks"]["orbitchat_proxy"]["external"] is True


def test_renderers_refuse_unassigned_production_inventory() -> None:
    with pytest.raises(ValueError, match="host-verified port assignments"):
        render_livekit_yaml(())
    with pytest.raises(ValueError, match="host-verified port assignments"):
        render_caddy_fragment(())
    with pytest.raises(ValueError, match="host-verified port assignments"):
        render_compose_env(())
