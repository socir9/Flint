from __future__ import annotations

import json
import time
from pathlib import Path

import pytest

from orbitchat_network.inventory import PortEntry
from orbitchat_network.manager import (
    OWNER_ID,
    FirewallLease,
    GatewayInfo,
    GatewayUnavailable,
    MappingLease,
    NetworkError,
    NetworkManager,
    PortConflict,
    classify_external_ipv4,
    make_lease,
)
from orbitchat_network.settings import NetworkSettings
from orbitchat_network.state import StateStore

TEST_ENTRY = PortEntry("test-https", "tcp", 62010, 62010, "test listener", True, "docker-published")


class FakeGateway:
    def __init__(self, now: float | None = None) -> None:
        self.now = time.time() if now is None else now
        self.info = GatewayInfo("192.168.1.1", "8.8.8.8", "pcp")
        self.created: list[str] = []
        self.created_ports: list[int] = []
        self.renewed: list[str] = []
        self.verified: list[str] = []
        self.deleted: list[str] = []
        self.requested_leases: list[int] = []
        self.occupied_smoke_ports: set[int] = set()
        self.discovery_calls: list[str] = []
        self.fail_discovery = False
        self.fail_mapping_name: str | None = None
        self.fail_renewals = 0

    def discover(self, protocol: str) -> GatewayInfo:
        self.discovery_calls.append(protocol)
        if self.fail_discovery:
            raise GatewayUnavailable("no gateway")
        return self.info

    def ensure_mapping(
        self, entry: PortEntry, lease_seconds: int, existing: dict[str, object] | None
    ) -> MappingLease:
        self.requested_leases.append(lease_seconds)
        if (
            entry.name == "router-smoke-temporary"
            and entry.external_port in self.occupied_smoke_ports
        ):
            raise PortConflict(f"foreign mapping at {entry.external_port}")
        if entry.name == self.fail_mapping_name:
            raise PortConflict(f"foreign mapping at {entry.external_port}")
        created = existing is None
        if created:
            self.created.append(entry.name)
            self.created_ports.append(entry.external_port)
        return make_lease(
            entry,
            "pcp",
            lease_seconds,
            self.now,
            external_ipv4=self.info.external_ipv4,
            created=created,
            native_state={"nonce": "a" * 24},
        )

    def renew_mapping(self, lease: MappingLease, lease_seconds: int) -> MappingLease:
        if self.fail_renewals:
            self.fail_renewals -= 1
            raise NetworkError("temporary gateway timeout")
        self.renewed.append(lease.name)
        return make_lease(
            TEST_ENTRY,
            lease.gateway_protocol,
            lease_seconds,
            self.now,
            external_ipv4=lease.external_ipv4,
            created=False,
            native_state=lease.native_state,
        )

    def verify_mapping(self, lease: MappingLease, lease_seconds: int) -> MappingLease:
        self.verified.append(lease.name)
        entry = PortEntry(
            lease.name,
            lease.protocol,  # type: ignore[arg-type]
            lease.internal_port,
            lease.external_port,
            "verified fake gateway mapping",
            False,
            "docker-published",
        )
        return make_lease(
            entry,
            lease.gateway_protocol,
            lease_seconds,
            self.now,
            external_ipv4=lease.external_ipv4,
            created=False,
            native_state=lease.native_state,
        )

    def delete_mapping(self, lease: MappingLease) -> str:
        assert lease.owner == OWNER_ID
        self.deleted.append(lease.name)
        return "FAKE_DELETE_VERIFIED"


class FakeFirewall:
    def __init__(self) -> None:
        self.created: list[str] = []
        self.deleted: list[str] = []
        self.renewed: list[str] = []

    def ensure_rules(
        self, entries: tuple[PortEntry, ...], lease_seconds: int
    ) -> tuple[FirewallLease, ...]:
        self.created.extend(entry.name for entry in entries)
        return tuple(
            FirewallLease(
                entry.name,
                entry.protocol,
                entry.external_port,
                1000 + lease_seconds,
                created_by_prepare=True,
            )
            for entry in entries
        )

    def renew_rules(self, leases: tuple[FirewallLease, ...], lease_seconds: int) -> None:
        self.renewed.extend(lease.name for lease in leases)

    def delete_rule(self, lease: FirewallLease) -> None:
        assert lease.owner == OWNER_ID
        self.deleted.append(lease.name)


def test_disabled_defaults_do_not_discover_or_change_state(tmp_path: Path) -> None:
    gateway = FakeGateway()
    firewall = FakeFirewall()
    settings = NetworkSettings(state_path=tmp_path / "state.json")
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
    )

    result = manager.prepare()

    assert result["automap"] == "DISABLED"
    assert gateway.created == []
    assert firewall.created == []
    assert not settings.state_path.exists()


def test_prepare_creates_finite_mapping_and_owned_firewall_rule(tmp_path: Path) -> None:
    gateway = FakeGateway()
    firewall = FakeFirewall()
    settings = NetworkSettings(
        automap_enabled=True,
        firewall_managed=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
        jitter=lambda _minimum, _maximum: 0.6,
    )

    result = manager.prepare()
    state = json.loads(settings.state_path.read_text(encoding="utf-8"))

    assert result["automap"] == "LOCAL_MAPPING_PASS"
    assert result["external_probe"] == "EXTERNAL_REACHABILITY_NOT_RUN"
    assert len(state["mappings"]) == 1
    assert state["mappings"][TEST_ENTRY.name]["lease_seconds"] == 900
    assert state["mappings"][TEST_ENTRY.name]["native_state"]["nonce"] == "a" * 24
    assert len(firewall.created) == 1


def test_prepare_fails_closed_and_rolls_back_created_state_on_foreign_conflict(
    tmp_path: Path,
) -> None:
    gateway = FakeGateway()
    gateway.fail_mapping_name = "conflict"
    firewall = FakeFirewall()
    second_entry = PortEntry("conflict", "tcp", 62011, 62011, "test", True, "docker-published")
    settings = NetworkSettings(
        automap_enabled=True,
        firewall_managed=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(TEST_ENTRY, second_entry),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
    )

    result = manager.prepare()

    assert result["automap"] == "BLOCKED"
    assert gateway.deleted == [TEST_ENTRY.name]
    assert set(firewall.deleted) == {TEST_ENTRY.name, second_entry.name}
    assert json.loads(settings.state_path.read_text(encoding="utf-8"))["mappings"] == {}


def test_required_automapping_propagates_no_gateway_failure(tmp_path: Path) -> None:
    gateway = FakeGateway()
    gateway.fail_discovery = True
    settings = NetworkSettings(
        automap_enabled=True,
        automap_required=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
    )

    with pytest.raises(GatewayUnavailable, match="no gateway"):
        manager.prepare()


@pytest.mark.parametrize(
    ("service", "protocol", "port", "owner"),
    [
        ("livekit-signaling-tls", "tcp", 8443, "n8n-serwer-caddy-1"),
        ("livekit-tcp-fallback", "tcp", 7881, "matrix-livekit-1"),
        ("livekit-turn-relay-50000", "udp", 50000, "matrix-livekit-1"),
        ("livekit-turn-relay-50100", "udp", 50100, "matrix-livekit-1"),
    ],
)
def test_prepare_refuses_foreign_host_port_before_discovery_or_mutation(
    tmp_path: Path, service: str, protocol: str, port: int, owner: str
) -> None:
    gateway = FakeGateway()
    firewall = FakeFirewall()
    occupied_service = PortEntry(
        service,
        protocol,  # type: ignore[arg-type]
        port,
        port,
        f"Foreign service owned by {owner}",
        True,
        "docker-published",
    )
    settings = NetworkSettings(
        automap_enabled=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(occupied_service,),
        state_store=StateStore(settings.state_path),
    )

    result = manager.prepare()

    assert result["automap"] == "BLOCKED"
    assert f"{owner} owns {protocol.upper()}/{port}" in str(result["reason"])
    assert gateway.discovery_calls == []
    assert gateway.created == []
    assert firewall.created == []


def test_shared_matrix_caddy_listeners_are_not_managed_or_released(tmp_path: Path) -> None:
    shared_caddy = (
        PortEntry("core-https", "tcp", 443, 443, "Matrix Caddy API/JTF", True, "caddy", False),
        PortEntry(
            "livekit-signaling-tls",
            "tcp",
            7880,
            9444,
            "Matrix Caddy SNI signaling slot",
            True,
            "caddy",
            False,
        ),
        PortEntry("storage-s3-tls", "tcp", 9000, 9443, "Matrix Caddy S3 SNI", True, "caddy", False),
    )
    rtc_entries = (
        PortEntry(
            "livekit-tcp-fallback",
            "tcp",
            62001,
            62001,
            "synthetic TCP fallback",
            True,
            "docker-published",
        ),
        PortEntry(
            "livekit-udp-mux", "udp", 62002, 62002, "synthetic UDP mux", True, "docker-published"
        ),
    )
    gateway = FakeGateway()
    firewall = FakeFirewall()
    settings = NetworkSettings(
        automap_enabled=True,
        firewall_managed=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(*shared_caddy, *rtc_entries),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
        jitter=lambda _minimum, _maximum: 0.6,
    )

    result = manager.prepare()
    released = manager.release()

    assert result["automap"] == "LOCAL_MAPPING_PASS"
    assert gateway.created_ports == [62001, 62002]
    assert gateway.deleted == ["livekit-udp-mux", "livekit-tcp-fallback"]
    assert firewall.created == ["livekit-tcp-fallback", "livekit-udp-mux"]
    assert released == ("livekit-udp-mux", "livekit-tcp-fallback")


def test_router_smoke_requires_explicit_opt_in(tmp_path: Path) -> None:
    gateway = FakeGateway()
    settings = NetworkSettings(state_path=tmp_path / "state.json")
    manager = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        state_store=StateStore(settings.state_path),
    )

    with pytest.raises(NetworkError, match="REAL_ROUTER_SMOKE=true"):
        manager.router_smoke()

    assert gateway.created == []


def test_opted_in_router_smoke_maps_and_deletes_only_a_temporary_high_port(
    tmp_path: Path,
) -> None:
    gateway = FakeGateway()
    firewall = FakeFirewall()
    settings = NetworkSettings(
        automap_enabled=False,
        real_router_smoke_enabled=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
        temporary_port=lambda: 62001,
        ddns_resolver=lambda _host: ("8.8.8.8",),
    )

    result = manager.router_smoke()

    assert result["result"] == "PASS"
    assert result["temporary_port"] == 62001
    assert result["lease_seconds"] == 120
    assert result["create_verify"] == "PASS"
    assert result["delete_verify"] == "FAKE_DELETE_VERIFIED"
    assert result["ddns_match"] == "MATCH"
    assert result["selected_protocol"] == "pcp"
    assert result["external_reachability"] == "NOT_TESTED"
    assert result["production_inventory_changed"] is False
    assert result["firewall_rules_changed"] is False
    assert gateway.created == ["router-smoke-temporary"]
    assert gateway.created_ports == [62001]
    assert gateway.requested_leases == [120]
    assert gateway.verified == ["router-smoke-temporary"]
    assert gateway.deleted == ["router-smoke-temporary"]
    assert firewall.created == []
    assert not settings.state_path.exists()


def test_router_smoke_skips_an_occupied_port_without_deleting_it(tmp_path: Path) -> None:
    gateway = FakeGateway()
    gateway.occupied_smoke_ports.add(62001)
    settings = NetworkSettings(
        automap_enabled=False,
        real_router_smoke_enabled=True,
        state_path=tmp_path / "state.json",
    )
    candidates = iter((62001, 62002))
    manager = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
        temporary_port=lambda: next(candidates),
        ddns_resolver=lambda _host: ("8.8.8.8",),
    )

    result = manager.router_smoke()

    assert result["temporary_port"] == 62002
    assert gateway.created_ports == [62002]
    assert gateway.deleted == ["router-smoke-temporary"]
    assert gateway.occupied_smoke_ports == {62001}


def test_router_smoke_reports_cgnat_and_ddns_mismatch_without_reachability_pass(
    tmp_path: Path,
) -> None:
    gateway = FakeGateway()
    gateway.info = GatewayInfo("192.168.1.1", "100.64.1.2", "pcp")
    settings = NetworkSettings(
        automap_enabled=False,
        real_router_smoke_enabled=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
        temporary_port=lambda: 62003,
        ddns_resolver=lambda _host: ("203.0.113.10",),
    )

    result = manager.router_smoke()

    assert result["external_ipv4_class"] == "CGNAT"
    assert result["possible_cgnat_or_double_nat"] is True
    assert result["ddns_match"] == "MISMATCH"
    assert result["external_reachability"] == "NOT_TESTED"


def test_router_smoke_rejects_a_port_inside_production_inventory(tmp_path: Path) -> None:
    gateway = FakeGateway()
    settings = NetworkSettings(real_router_smoke_enabled=True, state_path=tmp_path / "state.json")
    manager = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        temporary_port=lambda: TEST_ENTRY.external_port,
        ddns_resolver=lambda _host: (),
    )

    with pytest.raises(NetworkError, match="outside production inventory"):
        manager.router_smoke()

    assert gateway.created == []


def test_restart_reuses_owned_state_without_creating_duplicate_mapping(tmp_path: Path) -> None:
    gateway = FakeGateway()
    settings = NetworkSettings(automap_enabled=True, state_path=tmp_path / "state.json")
    store = StateStore(settings.state_path)
    first = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=store,
        clock=lambda: gateway.now,
        jitter=lambda _minimum, _maximum: 0.6,
    )
    first.prepare()
    created_before_restart = list(gateway.created)

    second = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=store,
        clock=lambda: gateway.now,
        jitter=lambda _minimum, _maximum: 0.6,
    )
    second.prepare()

    assert gateway.created == created_before_restart
    assert len(gateway.renewed) == 0


def test_renewal_uses_bounded_backoff_and_records_success(tmp_path: Path) -> None:
    gateway = FakeGateway()
    settings = NetworkSettings(automap_enabled=True, state_path=tmp_path / "state.json")
    waits: list[float] = []

    def sleep_and_advance(seconds: float) -> None:
        waits.append(seconds)
        gateway.now += seconds

    manager = NetworkManager(
        settings,
        gateway,
        FakeFirewall(),
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
        sleeper=sleep_and_advance,
        jitter=lambda _minimum, _maximum: 0,
    )
    manager.prepare()
    gateway.now += 600
    gateway.fail_renewals = 2

    renewed = manager.renew_due()

    assert renewed == (TEST_ENTRY.name,)
    assert waits == [1, 2]
    assert gateway.renewed == [TEST_ENTRY.name]


def test_release_deletes_only_owned_mapping_and_firewall_records(tmp_path: Path) -> None:
    gateway = FakeGateway()
    firewall = FakeFirewall()
    settings = NetworkSettings(
        automap_enabled=True,
        firewall_managed=True,
        state_path=tmp_path / "state.json",
    )
    manager = NetworkManager(
        settings,
        gateway,
        firewall,
        inventory=(TEST_ENTRY,),
        state_store=StateStore(settings.state_path),
        clock=lambda: gateway.now,
    )
    manager.prepare()

    released = manager.release()
    state = json.loads(settings.state_path.read_text(encoding="utf-8"))

    assert released == (TEST_ENTRY.name,)
    assert gateway.deleted == [TEST_ENTRY.name]
    assert firewall.deleted == [TEST_ENTRY.name]
    assert state["mappings"] == {}
    assert state["firewall"] == []


@pytest.mark.parametrize(
    ("address", "classification"),
    [
        ("100.64.1.2", "CGNAT"),
        ("192.168.1.1", "DOUBLE_NAT_OR_PRIVATE_WAN"),
        ("169.254.10.2", "NON_PUBLIC"),
        (None, "UNKNOWN"),
    ],
)
def test_non_public_wan_addresses_are_not_reported_as_internet_pass(
    address: str | None, classification: str
) -> None:
    assert classify_external_ipv4(address) == classification


def test_public_ipv4_is_classified_without_claiming_external_reachability() -> None:
    assert classify_external_ipv4("8.8.8.8") == "PUBLIC"
