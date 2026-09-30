from __future__ import annotations

import sys
from pathlib import Path

import pytest
import yaml

from orbitchat_network.cli import main
from orbitchat_network.inventory import STATIC_PORT_PLAN, validate_port_plan
from orbitchat_network.render import livekit_config, render_caddy_fragment, render_livekit_yaml


def test_rendered_livekit_config_matches_the_static_production_ports() -> None:
    config = yaml.safe_load(render_livekit_yaml())
    checked_in_config = yaml.safe_load(
        Path("../../deploy/livekit.production.example.yaml").read_text(encoding="utf-8")
    )

    assert config == livekit_config()
    assert config == checked_in_config
    assert config["port"] == 7880
    assert config["rtc"]["tcp_port"] == 7883
    assert config["rtc"]["udp_port"] == 7882
    assert "port_range_start" not in config["rtc"]
    assert "port_range_end" not in config["rtc"]
    assert config["turn"] == {"enabled": False}


def test_caddy_fragment_uses_private_aliases_and_fixed_tls_ports() -> None:
    fragment = render_caddy_fragment()

    assert "handle /api/*" in fragment
    assert "reverse_proxy http://orbitchat-api:8000" in fragment
    assert "https://ghostdrive.zapto.org:9447" in fragment
    assert "reverse_proxy http://orbitchat-livekit:7880" in fragment
    assert "https://ghostdrive.zapto.org:9443" in fragment
    assert "reverse_proxy http://orbitchat-minio:9000" in fragment
    assert "handle_path /api/*" not in fragment
    assert "/livekit" not in fragment
    assert "127.0.0.1" not in fragment
    assert "9444" not in fragment
    assert "9445" not in fragment
    assert "8443" not in fragment

    checked_in_fragment = Path("../caddy/orbitchat.caddy").read_text(encoding="utf-8")
    assert fragment.rstrip("\n") == checked_in_fragment.rstrip("\n")
    fixture = Path("tests/fixtures/matrix-caddyfile.caddy").read_text(encoding="utf-8")
    assert "ghostdrive.dynamic-dns.net:9443" in fixture
    assert "handle_path /clarity/*" in fixture
    assert "handle_path /ga/*" in fixture
    assert "handle_path /gsc/*" in fixture
    assert 'respond "JTF MCP gateway OK" 200' in fixture


def test_production_compose_publishes_only_the_selected_static_livekit_ports() -> None:
    compose = yaml.safe_load(
        Path("../../compose.production.example.yaml").read_text(encoding="utf-8")
    )
    services = compose["services"]
    livekit = services["livekit"]

    assert {name for name, service in services.items() if "ports" in service} == {"livekit"}
    assert livekit["ports"] == ["7883:7883/tcp", "7882:7882/udp"]
    assert livekit["volumes"][0]["source"] == "./deploy/livekit.production.example.yaml"
    assert "7880:7880" not in livekit["ports"]
    assert livekit["image"].endswith(
        "@sha256:483b8b7b5b0654f91f1e8bdc7b46fcd37fd9911612ecf627f97e3185a89825bd"
    )
    assert services["api"]["environment"]["ORBITCHAT_LIVEKIT_PUBLIC_URL"] == (
        "wss://ghostdrive.zapto.org:9447"
    )
    assert "ports" not in services["api"]
    assert "ports" not in services["minio"]
    assert services["minio"]["environment"]["MINIO_BROWSER"] == "off"
    assert services["api"]["networks"]["orbitchat_proxy"]["aliases"] == ["orbitchat-api"]
    assert livekit["networks"]["orbitchat_proxy"]["aliases"] == ["orbitchat-livekit"]
    assert services["minio"]["networks"]["orbitchat_proxy"]["aliases"] == ["orbitchat-minio"]
    assert compose["networks"]["orbitchat_proxy"]["external"] is True


def test_static_cli_has_no_router_or_firewall_lifecycle_commands(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    validate_port_plan(STATIC_PORT_PLAN)
    monkeypatch.setattr(sys, "argv", ["orbitchat-network", "validate"])

    assert main() == 0
    assert "Static production port plan is valid." in capsys.readouterr().out

    monkeypatch.setattr(sys, "argv", ["orbitchat-network", "prepare"])
    with pytest.raises(SystemExit, match="2"):
        main()
