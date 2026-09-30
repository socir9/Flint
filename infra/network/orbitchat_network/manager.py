from __future__ import annotations

import ipaddress
import random
import socket
import time
from collections.abc import Callable, Iterable
from contextlib import suppress
from dataclasses import asdict, dataclass, field, replace
from datetime import UTC, datetime
from typing import Protocol, TypeVar

from orbitchat_network.inventory import PORT_INVENTORY, PortEntry, validate_inventory
from orbitchat_network.settings import NetworkSettings
from orbitchat_network.state import StateStore

OWNER_ID = "orbitchat-network-manager-v1"
SMOKE_LEASE_SECONDS = 120
SMOKE_PORT_ATTEMPTS = 20
ResultT = TypeVar("ResultT")


def _empty_native_state() -> dict[str, str]:
    return {}


class NetworkError(RuntimeError):
    pass


class GatewayUnavailable(NetworkError):
    pass


class PortConflict(NetworkError):
    pass


@dataclass(frozen=True, slots=True)
class GatewayInfo:
    address: str
    external_ipv4: str | None
    protocol: str


@dataclass(frozen=True, slots=True)
class MappingLease:
    name: str
    protocol: str
    internal_port: int
    external_port: int
    external_ipv4: str | None
    lease_seconds: int
    expires_at: float
    last_renewal: float
    renew_at: float
    gateway_protocol: str
    owner: str = OWNER_ID
    owned: bool = True
    created_by_prepare: bool = False
    native_state: dict[str, str] = field(default_factory=_empty_native_state, repr=False)


@dataclass(frozen=True, slots=True)
class FirewallLease:
    name: str
    protocol: str
    external_port: int
    expires_at: float
    owner: str = OWNER_ID
    owned: bool = True
    created_by_prepare: bool = False


class GatewayAdapter(Protocol):
    def discover(self, protocol: str) -> GatewayInfo: ...

    def ensure_mapping(
        self, entry: PortEntry, lease_seconds: int, existing: dict[str, object] | None
    ) -> MappingLease: ...

    def renew_mapping(self, lease: MappingLease, lease_seconds: int) -> MappingLease: ...

    def verify_mapping(self, lease: MappingLease, lease_seconds: int) -> MappingLease: ...

    def delete_mapping(self, lease: MappingLease) -> str: ...


class FirewallAdapter(Protocol):
    def ensure_rules(
        self, entries: tuple[PortEntry, ...], lease_seconds: int
    ) -> tuple[FirewallLease, ...]: ...

    def renew_rules(self, leases: tuple[FirewallLease, ...], lease_seconds: int) -> None: ...

    def delete_rule(self, lease: FirewallLease) -> None: ...


def classify_external_ipv4(address: str | None) -> str:
    if address is None:
        return "UNKNOWN"
    parsed = ipaddress.ip_address(address)
    if not isinstance(parsed, ipaddress.IPv4Address):
        return "NOT_IPV4"
    if parsed in ipaddress.ip_network("100.64.0.0/10"):
        return "CGNAT"
    if any(
        parsed in network
        for network in (
            ipaddress.ip_network("10.0.0.0/8"),
            ipaddress.ip_network("172.16.0.0/12"),
            ipaddress.ip_network("192.168.0.0/16"),
        )
    ):
        return "DOUBLE_NAT_OR_PRIVATE_WAN"
    if not parsed.is_global:
        return "NON_PUBLIC"
    return "PUBLIC"


def resolve_ipv4_records(host: str) -> tuple[str, ...]:
    try:
        records = socket.getaddrinfo(host, None, socket.AF_INET, socket.SOCK_STREAM)
    except OSError:
        return ()
    return tuple(sorted({str(ipaddress.IPv4Address(record[4][0])) for record in records}))


class NetworkManager:
    def __init__(
        self,
        settings: NetworkSettings,
        gateway: GatewayAdapter,
        firewall: FirewallAdapter,
        *,
        inventory: tuple[PortEntry, ...] = PORT_INVENTORY,
        state_store: StateStore | None = None,
        clock: Callable[[], float] = time.time,
        sleeper: Callable[[float], None] = time.sleep,
        jitter: Callable[[float, float], float] = random.uniform,
        temporary_port: Callable[[], int] | None = None,
        ddns_resolver: Callable[[str], tuple[str, ...]] = resolve_ipv4_records,
    ) -> None:
        self.settings = settings
        self.gateway = gateway
        self.firewall = firewall
        self.inventory = inventory
        self.state_store = state_store or StateStore(settings.state_path)
        self.clock = clock
        self.sleeper = sleeper
        self.jitter = jitter
        self.temporary_port = temporary_port or (
            lambda: random.SystemRandom().randint(61000, 65535)
        )
        self.ddns_resolver = ddns_resolver

    def prepare(self) -> dict[str, object]:
        if not self.settings.automap_enabled:
            return self._status("DISABLED", None, None)

        state = self.state_store.load()
        prior_mappings: dict[str, dict[str, object]] = state["mappings"]
        mapping_records: dict[str, MappingLease] = {}
        new_mappings: list[MappingLease] = []
        firewall_records: tuple[FirewallLease, ...] = ()
        try:
            try:
                validate_inventory(self.inventory)
            except ValueError as exc:
                raise PortConflict(str(exc)) from exc
            managed_inventory = tuple(entry for entry in self.inventory if entry.network_managed)
            if not managed_inventory:
                raise GatewayUnavailable(
                    "host-verified LiveKit TCP/UDP port assignments are required before preparation"
                )
            gateway_info = self.gateway.discover(self.settings.automap_protocol)
            if self.settings.firewall_managed:
                firewall_records = self.firewall.ensure_rules(
                    managed_inventory, self.settings.lease_seconds
                )
                state["firewall"] = [asdict(record) for record in firewall_records]
                self.state_store.save(state)

            for entry in managed_inventory:
                existing = prior_mappings.get(entry.name)
                if existing is not None and existing.get("owner") != OWNER_ID:
                    raise PortConflict(f"state ownership conflict for {entry.name}")
                lease = self._schedule_lease(self._ensure_with_retry(entry, existing))
                if lease.created_by_prepare:
                    new_mappings.append(lease)
                self._validate_lease(entry, lease)
                mapping_records[entry.name] = lease
                if gateway_info.external_ipv4 is None:
                    gateway_info = GatewayInfo(
                        gateway_info.address, lease.external_ipv4, lease.gateway_protocol
                    )
                elif gateway_info.external_ipv4 != lease.external_ipv4:
                    raise NetworkError("gateway changed the external IPv4 during preparation")
                state["mappings"][entry.name] = self._lease_document(lease)
                self.state_store.save(state)

            state["gateway"] = asdict(gateway_info)
            self.state_store.save(state)
            return self._status("LOCAL_MAPPING_PASS", gateway_info, mapping_records.values())
        except NetworkError as exc:
            for lease in reversed(new_mappings):
                try:
                    self.gateway.delete_mapping(lease)
                    state["mappings"].pop(lease.name, None)
                except NetworkError:
                    pass
            for record in reversed(firewall_records):
                if record.created_by_prepare:
                    with suppress(NetworkError):
                        self.firewall.delete_rule(record)
            self.state_store.save(state)
            if self.settings.automap_required:
                raise
            return self._status("BLOCKED", None, (), reason=str(exc))

    def renew_due(self) -> tuple[str, ...]:
        state = self.state_store.load()
        renewed: list[str] = []
        now = self.clock()
        leases = [self._lease_from_document(item) for item in state["mappings"].values()]
        for lease in leases:
            if lease.owner != OWNER_ID or not lease.owned:
                continue
            if now < lease.renew_at:
                continue
            updated = self._schedule_lease(self._renew_with_retry(lease))
            state["mappings"][lease.name] = self._lease_document(updated)
            self.state_store.save(state)
            renewed.append(lease.name)
        if self.settings.firewall_managed:
            rules = tuple(self._firewall_from_document(item) for item in state["firewall"])
            self.firewall.renew_rules(rules, self.settings.lease_seconds)
        return tuple(renewed)

    def release(self) -> tuple[str, ...]:
        state = self.state_store.load()
        released: list[str] = []
        for document in reversed(tuple(state["mappings"].values())):
            lease = self._lease_from_document(document)
            if lease.owner != OWNER_ID or not lease.owned:
                continue
            self.gateway.delete_mapping(lease)
            state["mappings"].pop(lease.name, None)
            self.state_store.save(state)
            released.append(lease.name)
        for document in reversed(tuple(state["firewall"])):
            firewall_lease = self._firewall_from_document(document)
            if firewall_lease.owner != OWNER_ID or not firewall_lease.owned:
                continue
            self.firewall.delete_rule(firewall_lease)
            state["firewall"].remove(document)
            self.state_store.save(state)
        state["gateway"] = None
        self.state_store.save(state)
        return tuple(released)

    def router_smoke(self) -> dict[str, object]:
        if not self.settings.real_router_smoke_enabled:
            raise NetworkError(
                "real router smoke is disabled; explicitly set "
                "ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE=true"
            )
        started_at = time.monotonic()
        discovery_started = time.monotonic()
        gateway_info = self.gateway.discover(self.settings.automap_protocol)
        discovery_ms = round((time.monotonic() - discovery_started) * 1000)
        inventory_ports = {entry.external_port for entry in self.inventory}
        attempted_ports: set[int] = set()
        lease: MappingLease | None = None
        entry: PortEntry | None = None
        port: int | None = None
        create_started = time.monotonic()

        for _attempt in range(SMOKE_PORT_ATTEMPTS):
            candidate = self.temporary_port()
            if candidate in inventory_ports:
                raise NetworkError(
                    "temporary router smoke port must be high and outside production inventory"
                )
            if not 61000 <= candidate <= 65535:
                raise NetworkError(
                    "temporary router smoke port must be in the high-port range 61000-65535"
                )
            if candidate in inventory_ports or candidate in attempted_ports:
                continue
            attempted_ports.add(candidate)
            candidate_entry = PortEntry(
                name="router-smoke-temporary",
                protocol="tcp",
                internal_port=candidate,
                external_port=candidate,
                purpose="Explicit temporary router protocol smoke",
                required=False,
                exposure="docker-published",
            )
            try:
                candidate_lease = self.gateway.ensure_mapping(
                    candidate_entry, SMOKE_LEASE_SECONDS, existing=None
                )
            except PortConflict:
                continue
            if candidate_lease.external_port != candidate:
                with suppress(NetworkError):
                    self.gateway.delete_mapping(candidate_lease)
                continue
            lease = self._schedule_lease(candidate_lease)
            entry = candidate_entry
            port = candidate
            break

        create_ms = round((time.monotonic() - create_started) * 1000)
        if lease is None or entry is None or port is None:
            raise PortConflict(
                f"no unused temporary port found after {SMOKE_PORT_ATTEMPTS} bounded attempts"
            )

        query_started = time.monotonic()
        delete_verification: str | None = None
        try:
            if lease.owner != OWNER_ID or not lease.owned:
                raise PortConflict("temporary router smoke mapping is not OrbitChat-owned")
            self._validate_lease(entry, lease)
            verified_lease = self.gateway.verify_mapping(lease, SMOKE_LEASE_SECONDS)
            self._validate_lease(entry, verified_lease)
            if not 0 < verified_lease.lease_seconds <= SMOKE_LEASE_SECONDS:
                raise NetworkError("router smoke verification returned an invalid short lease")
            if (
                gateway_info.external_ipv4 is not None
                and gateway_info.external_ipv4 != verified_lease.external_ipv4
            ):
                raise NetworkError("gateway WAN IPv4 changed during router smoke")
            query_ms = round((time.monotonic() - query_started) * 1000)

            delete_started = time.monotonic()
            delete_verification = self.gateway.delete_mapping(verified_lease)
            delete_ms = round((time.monotonic() - delete_started) * 1000)
            if not delete_verification:
                raise NetworkError("router helper did not provide delete verification evidence")
        except Exception:
            with suppress(NetworkError):
                self.gateway.delete_mapping(lease)
            raise

        external_ipv4 = verified_lease.external_ipv4
        external_class = classify_external_ipv4(external_ipv4)
        try:
            ddns_a = self.ddns_resolver(self.settings.external_host)
        except OSError:
            ddns_a = ()
        ddns_match = (
            "NOT_RESOLVED" if not ddns_a else "MATCH" if external_ipv4 in ddns_a else "MISMATCH"
        )
        selected_protocol = verified_lease.gateway_protocol
        if selected_protocol == "pcp":
            protocol_status = {
                "PCP": "PASS",
                "NAT-PMP": "NOT_PROBED (PCP succeeded first)",
                "UPnP": "NOT_PROBED (preferred protocol succeeded)",
            }
        elif selected_protocol == "natpmp":
            protocol_status = {
                "PCP": "UNAVAILABLE",
                "NAT-PMP": "PASS",
                "UPnP": "NOT_PROBED (NAT-PMP succeeded)",
            }
        else:
            pcp_status = (
                "UNAVAILABLE"
                if self.settings.automap_protocol == "auto"
                else "NOT_PROBED (explicit UPnP selection)"
            )
            natpmp_status = (
                "UNAVAILABLE"
                if self.settings.automap_protocol == "auto"
                else "NOT_PROBED (explicit UPnP selection)"
            )
            protocol_status = {
                "PCP": pcp_status,
                "NAT-PMP": natpmp_status,
                "UPnP": "PASS",
            }
        return {
            "result": "PASS",
            "gateway": gateway_info.address,
            "protocols": protocol_status,
            "selected_protocol": selected_protocol,
            "external_ipv4": external_ipv4,
            "external_ipv4_class": external_class,
            "possible_cgnat_or_double_nat": external_class
            in {"CGNAT", "DOUBLE_NAT_OR_PRIVATE_WAN"},
            "ddns_a": list(ddns_a),
            "ddns_match": ddns_match,
            "internal_port": lease.internal_port,
            "temporary_port": port,
            "lease_seconds": verified_lease.lease_seconds,
            "create": "PASS",
            "create_verify": "PASS",
            "delete": "PASS",
            "delete_verify": delete_verification,
            "elapsed_ms": {
                "discovery": discovery_ms,
                "create": create_ms,
                "query_verify": query_ms,
                "delete_and_verify": delete_ms,
                "total": round((time.monotonic() - started_at) * 1000),
            },
            "external_reachability": "NOT_TESTED",
            "production_inventory_changed": False,
            "firewall_rules_changed": False,
        }

    def status(self) -> dict[str, object]:
        state = self.state_store.load()
        gateway_data = state.get("gateway")
        gateway_info = GatewayInfo(**gateway_data) if gateway_data else None
        leases = tuple(
            self._lease_from_document(document) for document in state["mappings"].values()
        )
        automap_state = (
            "LOCAL_MAPPING_PASS"
            if leases
            else ("DISABLED" if not self.settings.automap_enabled else "NOT_PREPARED")
        )
        return self._status(automap_state, gateway_info, leases)

    def _ensure_with_retry(
        self, entry: PortEntry, existing: dict[str, object] | None
    ) -> MappingLease:
        return self._retry(
            lambda: self.gateway.ensure_mapping(entry, self.settings.lease_seconds, existing),
            f"mapping {entry.name}",
        )

    def _renew_with_retry(self, lease: MappingLease) -> MappingLease:
        return self._retry(
            lambda: self.gateway.renew_mapping(lease, self.settings.lease_seconds),
            f"renewal {lease.name}",
            expires_at=lease.expires_at,
        )

    def _schedule_lease(self, lease: MappingLease) -> MappingLease:
        now = self.clock()
        remaining = lease.expires_at - now
        if remaining <= 0:
            return lease
        renewal_fraction = min(0.7, max(0.5, self.jitter(0.5, 0.7)))
        return replace(lease, last_renewal=now, renew_at=now + remaining * renewal_fraction)

    def _retry(
        self,
        action: Callable[[], ResultT],
        label: str,
        *,
        expires_at: float | None = None,
    ) -> ResultT:
        last_error: NetworkError | None = None
        for attempt in range(5):
            try:
                return action()
            except NetworkError as exc:
                last_error = exc
                delay_seconds = min(30, 2**attempt) + self.jitter(0.0, 0.25)
                if expires_at is not None and self.clock() + delay_seconds >= expires_at:
                    break
                if attempt < 4:
                    self.sleeper(delay_seconds)
        raise NetworkError(f"{label} failed after bounded retries: {last_error}") from last_error

    def _validate_lease(self, entry: PortEntry, lease: MappingLease) -> None:
        if lease.owner != OWNER_ID or not lease.owned:
            raise PortConflict(f"mapping {entry.name} is not OrbitChat-owned")
        if (
            lease.name != entry.name
            or lease.protocol != entry.protocol
            or lease.internal_port != entry.internal_port
            or lease.external_port != entry.external_port
        ):
            raise PortConflict(f"gateway changed the requested mapping for {entry.name}")
        if not 0 < lease.lease_seconds <= self.settings.lease_seconds:
            raise NetworkError(f"gateway did not grant a finite lease for {entry.name}")
        now = self.clock()
        if lease.expires_at <= now or not now < lease.renew_at < lease.expires_at:
            raise NetworkError(f"invalid lease schedule for {entry.name}")

    def _status(
        self,
        automap: str,
        gateway: GatewayInfo | None,
        leases: Iterable[MappingLease] | None,
        *,
        reason: str | None = None,
    ) -> dict[str, object]:
        lease_list = tuple(leases) if leases is not None else ()
        external_ipv4 = gateway.external_ipv4 if gateway else None
        external_class = classify_external_ipv4(external_ipv4)
        reachability = (
            "PUBLIC_REACHABILITY_BLOCKED_OR_UNVERIFIED"
            if external_class in {"CGNAT", "DOUBLE_NAT_OR_PRIVATE_WAN", "NON_PUBLIC"}
            else "EXTERNAL_REACHABILITY_NOT_RUN"
        )
        result: dict[str, object] = {
            "automap": automap,
            "protocol": gateway.protocol if gateway else self.settings.automap_protocol,
            "gateway": gateway.address if gateway else None,
            "external_ipv4": external_ipv4,
            "external_ipv4_class": external_class,
            "ddns_a": [],
            "ddns_aaaa": [],
            "ddns_match": "NOT_CHECKED",
            "cgnat": external_class == "CGNAT",
            "mappings": [
                {
                    "name": lease.name,
                    "protocol": lease.protocol,
                    "internal_port": lease.internal_port,
                    "external_port": lease.external_port,
                    "lease_expires_at": datetime.fromtimestamp(lease.expires_at, UTC).isoformat(),
                    "last_renewal": datetime.fromtimestamp(lease.last_renewal, UTC).isoformat(),
                    "owner": lease.owner,
                }
                for lease in lease_list
            ],
            "firewall": "managed" if self.settings.firewall_managed else "not-managed",
            "livekit": "NOT_PROBED",
            "storage": "NOT_PROBED",
            "external_probe": reachability,
        }
        if reason:
            result["reason"] = reason
        return result

    @staticmethod
    def _lease_document(lease: MappingLease) -> dict[str, object]:
        return asdict(lease)

    @staticmethod
    def _lease_from_document(document: dict[str, object]) -> MappingLease:
        return MappingLease(**document)  # type: ignore[arg-type]

    @staticmethod
    def _firewall_from_document(document: dict[str, object]) -> FirewallLease:
        return FirewallLease(**document)  # type: ignore[arg-type]


def make_lease(
    entry: PortEntry,
    gateway_protocol: str,
    lease_seconds: int,
    now: float,
    *,
    external_ipv4: str | None,
    created: bool,
    native_state: dict[str, str] | None = None,
) -> MappingLease:
    jitter = random.uniform(0.5, 0.7)
    return MappingLease(
        name=entry.name,
        protocol=entry.protocol,
        internal_port=entry.internal_port,
        external_port=entry.external_port,
        external_ipv4=external_ipv4,
        lease_seconds=lease_seconds,
        expires_at=now + lease_seconds,
        last_renewal=now,
        renew_at=now + lease_seconds * jitter,
        gateway_protocol=gateway_protocol,
        created_by_prepare=created,
        native_state=native_state or {},
    )
