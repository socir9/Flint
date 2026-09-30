from __future__ import annotations

import pytest

from orbitchat_network.inventory import (
    FORBIDDEN_EXTERNAL_PORTS,
    PORT_INVENTORY,
    PortEntry,
    build_inventory,
    validate_inventory,
)


def test_production_inventory_uses_only_public_service_ports() -> None:
    entries = {entry.name: entry for entry in PORT_INVENTORY}

    assert entries["core-https"].external_port == 443
    assert entries["livekit-signaling-tls"].external_port == 8443
    assert entries["storage-s3-tls"].external_port == 9443
    assert entries["livekit-tcp-fallback"].external_port == 7881
    assert entries["livekit-udp-mux"].external_port == 7882
    assert entries["livekit-turn-udp"].external_port == 3478
    assert entries["livekit-turn-tls"].external_port == 5349
    assert not FORBIDDEN_EXTERNAL_PORTS.intersection(
        entry.external_port for entry in PORT_INVENTORY
    )


def test_turn_relay_range_is_expanded_from_one_configured_range() -> None:
    entries = build_inventory(turn_relay_start=51000, turn_relay_end=51002)
    relays = [entry for entry in entries if entry.name.startswith("livekit-turn-relay-")]

    assert [entry.external_port for entry in relays] == [51000, 51001, 51002]
    assert all(
        entry.protocol == "udp" and entry.internal_port == entry.external_port for entry in relays
    )


def test_inventory_contract_has_required_fields() -> None:
    contract = PORT_INVENTORY[0].as_contract()

    assert set(contract) == {
        "name",
        "protocol",
        "internalPort",
        "externalPort",
        "purpose",
        "required",
        "exposure",
    }


def test_duplicate_protocol_port_pair_is_rejected() -> None:
    entry = PortEntry("test-a", "tcp", 10000, 10000, "test", True, "caddy")
    duplicate = PortEntry("test-b", "tcp", 10001, 10000, "test", True, "caddy")

    with pytest.raises(ValueError, match="duplicate public mapping"):
        validate_inventory((entry, duplicate))


@pytest.mark.parametrize("port", [0, 22, 3310, 5432, 6379, 7880, 8000, 9000, 9001, 2375, 2376])
def test_invalid_or_forbidden_public_port_is_rejected(port: int) -> None:
    with pytest.raises(ValueError):
        PortEntry("invalid", "tcp", 8443, port, "test", True, "caddy")


@pytest.mark.parametrize("port", [0, 5432, 6379, 9001, 65536])
def test_invalid_or_forbidden_internal_port_is_rejected(port: int) -> None:
    with pytest.raises(ValueError):
        PortEntry("invalid", "tcp", port, 8443, "test", True, "caddy")


def test_invalid_transport_is_rejected() -> None:
    with pytest.raises(ValueError, match="unsupported transport"):
        PortEntry("invalid", "sctp", 8443, 8443, "test", True, "caddy")  # type: ignore[arg-type]


def test_invalid_turn_range_is_rejected() -> None:
    with pytest.raises(ValueError, match="invalid LiveKit TURN relay range"):
        build_inventory(turn_relay_start=60000, turn_relay_end=59999)


def test_turn_relay_range_is_capped_to_a_finite_inventory() -> None:
    with pytest.raises(ValueError, match="must not exceed 100 ports"):
        build_inventory(turn_relay_start=50000, turn_relay_end=50100)
