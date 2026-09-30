from __future__ import annotations

from pathlib import Path

import pytest
import yaml

from orbitchat_network.inventory import (
    FORBIDDEN_EXTERNAL_PORTS,
    HOST_PORT_RESERVATIONS,
    STATIC_PORT_ASSIGNMENTS,
    HostPortReservation,
    PortAssignments,
    PortEntry,
    build_inventory,
    validate_available_port,
    validate_port_plan,
)

# Operator-confirmed host-listener candidates; router and firewall state remain unverified.
TEST_ASSIGNMENTS = PortAssignments(
    livekit_signaling_tls_port=9447,
    livekit_rtc_tcp_port=7883,
    livekit_rtc_udp_mux_port=7882,
)


def test_inventory_uses_only_explicit_host_verified_assignments() -> None:
    inventory = build_inventory(TEST_ASSIGNMENTS)
    entries = {entry.name: entry for entry in inventory}

    assert entries["core-https"].external_port == 443
    assert entries["core-https"].requires_new_host_port is False
    assert entries["livekit-signaling-tls"].external_port == 9447
    assert entries["livekit-signaling-tls"].requires_new_host_port is True
    assert entries["storage-s3-tls"].external_port == 9443
    assert entries["storage-s3-tls"].requires_new_host_port is False
    assert entries["livekit-tcp-fallback"].external_port == 7883
    assert entries["livekit-udp-mux"].external_port == 7882
    assert not any(entry.name.startswith("livekit-turn") for entry in inventory)
    assert not FORBIDDEN_EXTERNAL_PORTS.intersection(
        entry.external_port for entry in inventory if entry.requires_new_host_port
    )


def test_inventory_contract_has_required_fields() -> None:
    contract = build_inventory(TEST_ASSIGNMENTS)[0].as_contract()

    assert set(contract) == {
        "name",
        "protocol",
        "internalPort",
        "externalPort",
        "purpose",
        "required",
        "exposure",
        "requiresNewHostPort",
    }


def test_duplicate_protocol_port_pair_is_rejected() -> None:
    entry = PortEntry("test-a", "tcp", 10000, 10000, "test", True, "caddy")
    duplicate = PortEntry("test-b", "tcp", 10001, 10000, "test", True, "caddy")

    with pytest.raises(ValueError, match="duplicate public mapping"):
        validate_port_plan((entry, duplicate))


@pytest.mark.parametrize("port", [0, 22, 3310, 5432, 6379, 7880, 8000, 9000, 9001, 2375, 2376])
def test_invalid_or_forbidden_public_port_is_rejected(port: int) -> None:
    with pytest.raises(ValueError):
        PortEntry("invalid", "tcp", 8443, port, "test", True, "caddy")


@pytest.mark.parametrize("port", [0, 5432, 6379, 9001, 65536])
def test_invalid_or_forbidden_internal_port_is_rejected(port: int) -> None:
    with pytest.raises(ValueError):
        PortEntry("invalid", "tcp", port, 8443, "test", True, "docker-published")


def test_invalid_transport_is_rejected() -> None:
    with pytest.raises(ValueError, match="unsupported transport"):
        PortEntry("invalid", "sctp", 8443, 8443, "test", True, "caddy")  # type: ignore[arg-type]


def test_static_assignments_match_the_operator_selected_ports() -> None:
    assert PortAssignments(9447, 7883, 7882) == STATIC_PORT_ASSIGNMENTS


@pytest.mark.parametrize(("protocol", "port"), [("tcp", 9447), ("tcp", 7883), ("udp", 7882)])
def test_selected_static_ports_are_unreserved(protocol: str, port: int) -> None:
    validate_available_port(protocol, port)  # type: ignore[arg-type]


def test_host_n8n_8443_conflict_is_reported_by_owner() -> None:
    with pytest.raises(ValueError, match="n8n-serwer-caddy-1 owns TCP/8443"):
        PortAssignments(
            livekit_signaling_tls_port=8443,
            livekit_rtc_tcp_port=62001,
            livekit_rtc_udp_mux_port=62002,
        )


def test_existing_caddy_listener_cannot_be_reused_for_signaling() -> None:
    with pytest.raises(ValueError, match="matrix-caddy-1 owns TCP/9443"):
        PortAssignments(
            livekit_signaling_tls_port=9443,
            livekit_rtc_tcp_port=7883,
            livekit_rtc_udp_mux_port=7882,
        )


@pytest.mark.parametrize(
    ("protocol", "port", "owner"),
    [
        ("tcp", 8443, "n8n-serwer-caddy-1"),
        ("tcp", 7881, "matrix-livekit-1"),
        ("tcp", 9445, "Technolutions WordPress"),
        ("tcp", 3478, "coturn"),
        ("udp", 3478, "coturn"),
        ("udp", 49160, "coturn"),
        ("udp", 49259, "coturn"),
        ("udp", 50000, "matrix-livekit-1"),
        ("udp", 50100, "matrix-livekit-1"),
    ],
)
def test_foreign_host_ports_are_rejected_before_inventory_generation(
    protocol: str, port: int, owner: str
) -> None:
    with pytest.raises(ValueError, match=owner):
        PortAssignments(
            livekit_signaling_tls_port=9447,
            livekit_rtc_tcp_port=port if protocol == "tcp" else 7883,
            livekit_rtc_udp_mux_port=port if protocol == "udp" else 7882,
        )


def test_inventory_validator_rejects_foreign_mapping_injected_directly() -> None:
    foreign = PortEntry(
        "foreign-test", "tcp", 7881, 7881, "Matrix LiveKit", True, "docker-published"
    )

    with pytest.raises(ValueError, match="matrix-livekit-1"):
        validate_port_plan((foreign,))


def test_operator_host_fixture_records_gateway_firewall_and_free_ports() -> None:
    fixture = yaml.safe_load(
        Path("tests/fixtures/matrix-port-conflicts.yaml").read_text(encoding="utf-8")
    )

    assert fixture["host"]["gateway"] == "192.168.1.1"
    assert fixture["host"]["interface"] == "enp5s0"
    assert fixture["host"]["firewall"] == {
        "manager": "ufw",
        "active": True,
        "firewalld_installed": False,
        "default_incoming": "deny",
        "default_outgoing": "allow",
        "default_routed": "deny",
    }
    assert set(fixture["host"]["listener_snapshot"]["free_tcp"]) == {7883, 9447}
    assert fixture["host"]["listener_snapshot"]["free_udp"] == [7882]
    assert fixture["caddy"]["active_listener_tcp"] == [443, 8448, 9443, 9444, 9446]
    assert 9445 in fixture["caddy"]["published_tcp"]
    assert "Technolutions WordPress" in fixture["caddy"]["port_9445_note"]


def test_operator_host_fixture_matches_all_typed_foreign_reservations() -> None:
    fixture = yaml.safe_load(
        Path("tests/fixtures/matrix-port-conflicts.yaml").read_text(encoding="utf-8")
    )
    fixture_reservations = {
        HostPortReservation(**reservation) for reservation in fixture["foreign_reservations"]
    }

    assert fixture_reservations == set(HOST_PORT_RESERVATIONS)
