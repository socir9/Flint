from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

import orbitchat_network.cli as network_cli
from orbitchat_network.firewall import CommandResult
from orbitchat_network.gateway import NativeGatewayAdapter, default_ipv4_route
from orbitchat_network.inventory import PortEntry
from orbitchat_network.manager import GatewayUnavailable, NetworkError, PortConflict
from orbitchat_network.settings import NetworkSettings

ENTRY = PortEntry("core-https", "tcp", 443, 443, "Caddy HTTPS", True, "caddy")


class FakeRunner:
    def __init__(self) -> None:
        self.calls: list[tuple[str, ...]] = []
        self.pcp: CommandResult = CommandResult(
            0,
            json.dumps(
                {
                    "status": "mapped",
                    "gateway_protocol": "pcp",
                    "external_ipv4": "8.8.8.8",
                    "external_port": 443,
                    "lease_seconds": 900,
                }
            ),
            "",
        )
        self.pcp_discovery: CommandResult = CommandResult(
            0,
            json.dumps(
                {
                    "status": "capabilities",
                    "gateway": "192.168.1.1",
                    "internal_ipv4": "192.168.1.42",
                    "pcp": "PASS",
                    "natpmp": "NOT_PROBED_PCP_SUCCEEDED",
                    "selected": "pcp",
                    "external_ipv4": None,
                }
            ),
            "",
        )
        self.upnp: CommandResult = CommandResult(
            0,
            json.dumps(
                {
                    "status": "mapped",
                    "protocol": "upnp-igd2",
                    "gateway": "192.168.1.1",
                    "external_ipv4": "8.8.8.8",
                    "external_port": 443,
                    "lease_seconds": 900,
                }
            ),
            "",
        )
        self.upnp_inspection: CommandResult = CommandResult(
            0,
            json.dumps(
                {
                    "status": "inspected",
                    "gateway": "192.168.1.1",
                    "external_ipv4": "8.8.8.8",
                    "external_port": 443,
                    "protocol": "upnp-igd2",
                    "transport": "TCP",
                    "internal_client": "192.168.1.42",
                    "internal_port": 443,
                    "description": "OrbitChat:core-https",
                    "enabled": True,
                    "lease_seconds": 120,
                }
            ),
            "",
        )
        self.upnp_discovery: CommandResult = CommandResult(
            0,
            json.dumps(
                {
                    "status": "discovered",
                    "gateway": "192.168.1.1",
                    "external_ipv4": "8.8.8.8",
                    "protocol": "upnp-igd2",
                }
            ),
            "",
        )

    def run(self, args: tuple[str, ...], timeout: float = 10.0) -> CommandResult:
        self.calls.append(args)
        if args == ("ip", "-j", "route", "show", "default"):
            return CommandResult(
                0,
                json.dumps(
                    [
                        {
                            "gateway": "192.168.1.1",
                            "dev": "eth0",
                            "metric": 100,
                            "prefsrc": "192.168.1.42",
                        }
                    ]
                ),
                "",
            )
        if args == ("ip", "-j", "address", "show", "dev", "eth0"):
            return CommandResult(
                0,
                json.dumps(
                    [
                        {
                            "addr_info": [
                                {"family": "inet", "scope": "global", "local": "192.168.1.42"}
                            ]
                        }
                    ]
                ),
                "",
            )
        if args[0].endswith("orbitchat-pcpctl") and args[1] == "discover":
            return self.pcp_discovery
        if args[0].endswith("orbitchat-pcpctl"):
            return self.pcp
        if args[0].endswith("orbitchat-upnpctl") and args[1] == "discover":
            return self.upnp_discovery
        if args[0].endswith("orbitchat-upnpctl") and args[1] == "inspect":
            return self.upnp_inspection
        if args[0].endswith("orbitchat-upnpctl"):
            return self.upnp
        return CommandResult(127, "", "not found")


def _adapter(runner: FakeRunner, protocol: str = "auto") -> NativeGatewayAdapter:
    return NativeGatewayAdapter(
        NetworkSettings(
            automap_enabled=True,
            automap_protocol=protocol,  # type: ignore[arg-type]
        ),
        runner,
        clock=lambda: 1000.0,
        ddns_resolver=lambda _host: ("8.8.8.8",),
    )


def test_default_gateway_selection_uses_route_interface_and_preferred_source() -> None:
    route = default_ipv4_route(FakeRunner())

    assert route.gateway == "192.168.1.1"
    assert route.interface == "eth0"
    assert route.internal_ipv4 == "192.168.1.42"


def test_invalid_route_output_fails_closed() -> None:
    runner = FakeRunner()
    runner.run = lambda _args, timeout=10.0: CommandResult(0, "[]", "")  # type: ignore[method-assign]

    with pytest.raises(GatewayUnavailable, match="no private IPv4 default gateway"):
        default_ipv4_route(runner)


def test_pcp_native_mapping_uses_default_gateway_and_persisted_nonce() -> None:
    runner = FakeRunner()
    adapter = _adapter(runner)
    adapter.discover("auto")

    lease = adapter.ensure_mapping(ENTRY, 900, None)
    helper_call = next(call for call in runner.calls if call[0].endswith("orbitchat-pcpctl"))

    assert helper_call[1:6] == ("map", "192.168.1.1", "auto", "tcp", "443")
    assert len(helper_call[7]) == 24
    assert helper_call[8:] == ("0.0.0.0", "443")
    assert lease.gateway_protocol == "pcp"
    assert lease.native_state["nonce"] == helper_call[7]


def test_auto_mode_falls_back_to_igd2_only_when_pcp_gateway_is_unavailable() -> None:
    runner = FakeRunner()
    runner.pcp = CommandResult(4, "", "PCP_NATPMP_GATEWAY_UNAVAILABLE\n")
    adapter = _adapter(runner)
    adapter.discover("auto")

    lease = adapter.ensure_mapping(ENTRY, 900, None)

    assert lease.gateway_protocol == "upnp-igd2"
    assert any(call[0].endswith("orbitchat-upnpctl") and call[1] == "map" for call in runner.calls)


def test_auto_mode_never_falls_back_after_a_port_conflict() -> None:
    runner = FakeRunner()
    runner.pcp = CommandResult(5, "", "PORT_CONFLICT\n")
    adapter = _adapter(runner)
    adapter.discover("auto")

    with pytest.raises(PortConflict):
        adapter.ensure_mapping(ENTRY, 900, None)

    assert not any(call[0].endswith("orbitchat-upnpctl") for call in runner.calls)


def test_explicit_upnp_mode_does_not_call_pcp() -> None:
    runner = FakeRunner()
    adapter = _adapter(runner, "upnp")
    info = adapter.discover("upnp")
    lease = adapter.ensure_mapping(ENTRY, 900, None)

    assert info.protocol == "upnp-igd2"
    assert lease.gateway_protocol == "upnp-igd2"
    assert not any(call[0].endswith("orbitchat-pcpctl") for call in runner.calls)


def test_pcp_restart_reuses_nonce_and_delete_uses_same_gateway_protocol(tmp_path: Path) -> None:
    runner = FakeRunner()
    adapter = _adapter(runner)
    adapter.discover("auto")
    lease = adapter.ensure_mapping(ENTRY, 900, None)
    adapter.delete_mapping(lease)

    helper_calls = [call for call in runner.calls if call[0].endswith("orbitchat-pcpctl")]
    assert helper_calls[1][1:5] == ("delete", "192.168.1.1", "pcp", "tcp")
    assert helper_calls[1][6] == lease.native_state["nonce"]


def test_existing_upnp_owned_entry_is_targeted_for_renewal() -> None:
    runner = FakeRunner()
    adapter = _adapter(runner)
    adapter.discover("auto")
    existing = {
        "gateway_protocol": "upnp-igd2",
        "native_state": {"internal_ipv4": "192.168.1.42"},
    }

    lease = adapter.ensure_mapping(ENTRY, 900, existing)

    assert lease.gateway_protocol == "upnp-igd2"
    call = next(call for call in runner.calls if call[0].endswith("orbitchat-upnpctl"))
    assert call[1:] == (
        "map",
        "192.168.1.1",
        "192.168.1.42",
        "443",
        "TCP",
        "443",
        "900",
        "core-https",
    )


def test_upnp_mapping_verification_uses_read_only_exact_inspection() -> None:
    runner = FakeRunner()
    adapter = _adapter(runner, "upnp")
    adapter.discover("upnp")
    lease = adapter.ensure_mapping(ENTRY, 900, None)

    verified = adapter.verify_mapping(lease, 120)
    inspect_call = next(
        call
        for call in runner.calls
        if call[0].endswith("orbitchat-upnpctl") and call[1] == "inspect"
    )

    assert inspect_call[1:] == (
        "inspect",
        "192.168.1.1",
        "192.168.1.42",
        "443",
        "TCP",
        "443",
        "120",
        "core-https",
    )
    assert verified.lease_seconds == 120
    assert verified.external_port == ENTRY.external_port


def test_upnp_mapping_verification_rejects_a_changed_internal_target() -> None:
    runner = FakeRunner()
    runner.upnp_inspection = CommandResult(
        0,
        json.dumps(
            {
                "status": "inspected",
                "gateway": "192.168.1.1",
                "external_ipv4": "8.8.8.8",
                "external_port": 443,
                "protocol": "upnp-igd2",
                "transport": "TCP",
                "internal_client": "192.168.1.99",
                "internal_port": 443,
                "description": "OrbitChat:core-https",
                "enabled": True,
                "lease_seconds": 120,
            }
        ),
        "",
    )
    adapter = _adapter(runner, "upnp")
    adapter.discover("upnp")
    lease = adapter.ensure_mapping(ENTRY, 900, None)

    with pytest.raises(NetworkError, match="did not match the expected owner and target"):
        adapter.verify_mapping(lease, 120)


def test_malformed_mapping_helper_response_fails_closed() -> None:
    runner = FakeRunner()
    runner.pcp = CommandResult(
        0,
        json.dumps(
            {
                "status": "mapped",
                "gateway_protocol": "pcp",
                "external_ipv4": "not-an-ip",
                "external_port": 443,
                "lease_seconds": 900,
            }
        ),
        "",
    )
    adapter = _adapter(runner)
    adapter.discover("auto")

    with pytest.raises(NetworkError, match="malformed mapping data"):
        adapter.ensure_mapping(ENTRY, 900, None)

    assert not any(call[0].endswith("orbitchat-upnpctl") for call in runner.calls)


def test_read_only_discovery_prefers_pcp_and_does_not_map() -> None:
    runner = FakeRunner()
    adapter = _adapter(runner)

    result = adapter.discover_protocols()

    assert result["discovery"] == "READ_ONLY"
    assert result["protocols"] == {
        "PCP": "PASS",
        "NAT-PMP": "NOT_PROBED_PCP_SUCCEEDED",
        "UPnP": "PASS",
    }
    assert result["selected"] == "pcp"
    assert result["external_ipv4"] == "8.8.8.8"
    assert result["external_ipv4_source"] == "upnp-igd2"
    assert result["ddns_match"] == "MATCH"
    assert result["mapping_changed"] is False
    assert result["firewall_changed"] is False
    helper_calls = [call for call in runner.calls if "orbitchat-" in call[0]]
    assert [call[1] for call in helper_calls] == ["discover", "discover"]


def test_read_only_discovery_uses_natpmp_after_pcp_unsupported_and_reports_cgnat() -> None:
    runner = FakeRunner()
    runner.pcp_discovery = CommandResult(
        0,
        json.dumps(
            {
                "status": "capabilities",
                "gateway": "192.168.1.1",
                "internal_ipv4": "192.168.1.42",
                "pcp": "UNSUPPORTED",
                "natpmp": "PASS",
                "selected": "natpmp",
                "external_ipv4": "100.64.1.2",
            }
        ),
        "",
    )
    runner.upnp_discovery = CommandResult(3, "", "NO_UPNP_IGD2_AT_DEFAULT_GATEWAY\n")

    result = _adapter(runner).discover_protocols()

    assert result["protocols"] == {
        "PCP": "UNSUPPORTED",
        "NAT-PMP": "PASS",
        "UPnP": "UNAVAILABLE",
    }
    assert result["selected"] == "natpmp"
    assert result["external_ipv4"] == "100.64.1.2"
    assert result["external_ipv4_source"] == "natpmp"
    assert result["external_ipv4_class"] == "CGNAT"
    assert result["possible_cgnat_or_double_nat"] is True
    assert result["ddns_match"] == "MISMATCH"
    assert [call[1] for call in runner.calls if call[0].endswith("orbitchat-pcpctl")] == [
        "discover"
    ]


def test_explicit_upnp_discovery_does_not_probe_pcp_or_natpmp() -> None:
    runner = FakeRunner()

    result = _adapter(runner, "upnp").discover_protocols()

    assert result["protocols"] == {
        "PCP": "NOT_PROBED_BY_CONFIGURATION",
        "NAT-PMP": "NOT_PROBED_BY_CONFIGURATION",
        "UPnP": "PASS",
    }
    assert result["selected"] == "upnp"
    assert not any(call[0].endswith("orbitchat-pcpctl") for call in runner.calls)
    assert not any(call[1] in {"map", "delete"} for call in runner.calls if "orbitchat-" in call[0])


@pytest.mark.parametrize("command", ["status", "discover"])
def test_cli_read_only_commands_discover_without_port_assignments_or_mapping(
    command: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    tmp_path: Path,
) -> None:
    runner = FakeRunner()
    settings = NetworkSettings(
        automap_enabled=True,
        state_path=tmp_path / "state.json",
    )
    monkeypatch.setattr(
        network_cli.NetworkSettings,
        "from_env",
        classmethod(lambda _cls: settings),
    )
    monkeypatch.setattr(network_cli, "SubprocessRunner", lambda: runner)
    monkeypatch.setattr(sys, "argv", ["orbitchat-network", command])

    assert network_cli.main() == 0
    result = json.loads(capsys.readouterr().out)
    assert result["discovery"] == "READ_ONLY"
    assert result["selected"] == "pcp"
    assert result["mapping_changed"] is False
    assert not any(call[1] in {"map", "delete"} for call in runner.calls if "orbitchat-" in call[0])
    assert not settings.state_path.exists()


def test_upnp_mapping_from_a_different_gateway_is_rejected() -> None:
    runner = FakeRunner()
    runner.upnp = CommandResult(
        0,
        json.dumps(
            {
                "status": "mapped",
                "protocol": "upnp-igd2",
                "gateway": "192.168.1.254",
                "external_ipv4": "8.8.8.8",
                "external_port": 443,
                "lease_seconds": 900,
            }
        ),
        "",
    )
    adapter = _adapter(runner, "upnp")
    adapter.discover("upnp")

    with pytest.raises(NetworkError, match="unexpected gateway"):
        adapter.ensure_mapping(ENTRY, 900, None)
