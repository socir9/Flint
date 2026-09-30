from __future__ import annotations

import pytest

from orbitchat_network.inventory import (
    FORBIDDEN_EXTERNAL_PORTS,
    HOST_PORT_RESERVATIONS,
    PortAssignments,
    PortEntry,
    build_inventory,
    build_inventory_from_env,
    validate_inventory,
    validate_managed_port,
    validate_relay_range,
)

# Synthetic fixture ports for local rendering/tests only; not host availability claims.
TEST_ASSIGNMENTS = PortAssignments(
    livekit_signaling_tls_port=9444,
    livekit_rtc_tcp_port=62001,
    livekit_rtc_udp_mux_port=62002,
)


def test_inventory_uses_only_explicit_host_verified_assignments() -> None:
    inventory = build_inventory(TEST_ASSIGNMENTS)
    entries = {entry.name: entry for entry in inventory}

    assert entries["core-https"].external_port == 443
    assert entries["core-https"].network_managed is False
    assert entries["livekit-signaling-tls"].external_port == 9444
    assert entries["livekit-signaling-tls"].network_managed is False
    assert entries["storage-s3-tls"].external_port == 9443
    assert entries["storage-s3-tls"].network_managed is False
    assert entries["livekit-tcp-fallback"].external_port == 62001
    assert entries["livekit-udp-mux"].external_port == 62002
    assert not any(entry.name.startswith("livekit-turn") for entry in inventory)
    assert not FORBIDDEN_EXTERNAL_PORTS.intersection(
        entry.external_port for entry in inventory if entry.network_managed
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
        validate_relay_range(60000, 59999)


def test_turn_relay_range_is_capped_to_a_finite_inventory() -> None:
    with pytest.raises(ValueError, match="must not exceed 100 ports"):
        validate_relay_range(51000, 51100)


def test_matrix_owned_turn_relay_range_is_rejected() -> None:
    with pytest.raises(ValueError, match="matrix-livekit-1 owns UDP/50000"):
        validate_relay_range(50000, 50099)
    with pytest.raises(ValueError, match="matrix-livekit-1 owns UDP/50100"):
        validate_managed_port("udp", 50100)


def test_missing_host_verified_assignments_fail_closed() -> None:
    with pytest.raises(ValueError, match="ORBITCHAT_CADDY_LIVEKIT_TLS_PORT"):
        build_inventory_from_env({})


def test_host_n8n_8443_conflict_is_reported_by_owner() -> None:
    with pytest.raises(ValueError, match="n8n-serwer-caddy-1 owns TCP/8443"):
        PortAssignments(
            livekit_signaling_tls_port=8443,
            livekit_rtc_tcp_port=62001,
            livekit_rtc_udp_mux_port=62002,
        )


def test_existing_storage_caddy_listener_cannot_be_reused_for_signaling() -> None:
    with pytest.raises(ValueError, match="cannot share the S3 listener port 9443"):
        PortAssignments(
            livekit_signaling_tls_port=9443,
            livekit_rtc_tcp_port=62001,
            livekit_rtc_udp_mux_port=62002,
        )


@pytest.mark.parametrize(
    ("protocol", "port", "owner"),
    [
        ("tcp", 8443, "n8n-serwer-caddy-1"),
        ("tcp", 7881, "matrix-livekit-1"),
        ("udp", 50000, "matrix-livekit-1"),
        ("udp", 50100, "matrix-livekit-1"),
    ],
)
def test_foreign_host_ports_are_rejected_before_inventory_generation(
    protocol: str, port: int, owner: str
) -> None:
    with pytest.raises(ValueError, match=owner):
        PortAssignments(
            livekit_signaling_tls_port=9444,
            livekit_rtc_tcp_port=port if protocol == "tcp" else 62001,
            livekit_rtc_udp_mux_port=port if protocol == "udp" else 62002,
        )


def test_inventory_validator_rejects_foreign_mapping_injected_directly() -> None:
    foreign = PortEntry(
        "foreign-test", "tcp", 7881, 7881, "Matrix LiveKit", True, "docker-published"
    )

    with pytest.raises(ValueError, match="matrix-livekit-1"):
        validate_inventory((foreign,))


def test_operator_host_reservation_fixture_covers_reported_conflicts() -> None:
    reservations = {
        (item.owner, item.protocol, item.start, item.end) for item in HOST_PORT_RESERVATIONS
    }

    assert ("n8n-serwer-caddy-1", "tcp", 8443, 8443) in reservations
    assert ("matrix-livekit-1", "tcp", 7881, 7881) in reservations
    assert ("matrix-livekit-1", "udp", 50000, 50100) in reservations
