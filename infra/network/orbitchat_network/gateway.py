from __future__ import annotations

import json
import secrets
import time
from collections.abc import Callable
from dataclasses import dataclass
from ipaddress import IPv4Address
from pathlib import Path
from typing import Any, cast

from orbitchat_network.firewall import CommandRunner, SubprocessRunner
from orbitchat_network.inventory import PortEntry
from orbitchat_network.manager import (
    GatewayInfo,
    GatewayUnavailable,
    MappingLease,
    NetworkError,
    PortConflict,
    classify_external_ipv4,
    make_lease,
    resolve_ipv4_records,
)
from orbitchat_network.settings import NetworkSettings


@dataclass(frozen=True, slots=True)
class DefaultRoute:
    gateway: str
    interface: str
    internal_ipv4: str


def default_ipv4_route(runner: CommandRunner) -> DefaultRoute:
    route_result = runner.run(("ip", "-j", "route", "show", "default"))
    if route_result.returncode != 0:
        raise GatewayUnavailable("could not inspect the host's IPv4 default route")
    try:
        routes: Any = json.loads(route_result.stdout)
    except json.JSONDecodeError as exc:
        raise GatewayUnavailable("IPv4 route output is not valid JSON") from exc
    if not isinstance(routes, list):
        raise GatewayUnavailable("IPv4 route output must be a JSON array")
    route_items = cast(list[object], routes)
    candidates: list[dict[str, object]] = []
    for item in route_items:
        if not isinstance(item, dict):
            continue
        route_item = cast(dict[str, object], item)
        gateway = route_item.get("gateway")
        device_name = route_item.get("dev")
        if not isinstance(gateway, str) or not isinstance(device_name, str):
            continue
        try:
            private_gateway = IPv4Address(gateway).is_private
        except ValueError:
            continue
        if private_gateway:
            candidates.append(route_item)
    if not candidates:
        raise GatewayUnavailable("no private IPv4 default gateway was found")

    def route_metric(item: dict[str, object]) -> int:
        metric = item.get("metric", 0)
        return metric if isinstance(metric, int) else 0

    candidates.sort(key=route_metric)
    if len(candidates) > 1 and candidates[0].get("metric", 0) == candidates[1].get("metric", 0):
        raise GatewayUnavailable("multiple equal-metric IPv4 default gateways are ambiguous")
    route: dict[str, Any] = candidates[0]
    interface_value = route.get("dev")
    if not isinstance(interface_value, str):
        raise GatewayUnavailable("default route has no interface")
    interface = interface_value

    address_result = runner.run(("ip", "-j", "address", "show", "dev", interface))
    if address_result.returncode != 0:
        raise GatewayUnavailable("could not inspect the default-route interface address")
    try:
        devices: Any = json.loads(address_result.stdout)
    except json.JSONDecodeError as exc:
        raise GatewayUnavailable("interface address output is not valid JSON") from exc
    if not isinstance(devices, list):
        raise GatewayUnavailable("interface address output must be a JSON array")
    device_items = cast(list[object], devices)
    device: dict[str, object] | None = next(
        (cast(dict[str, object], item) for item in device_items if isinstance(item, dict)), None
    )
    raw_infos_value: object = device.get("addr_info", []) if device else []
    if not isinstance(raw_infos_value, list):
        raise GatewayUnavailable("interface address details must be a JSON array")
    address_items = cast(list[object], raw_infos_value)
    addresses: list[str] = []
    for item in address_items:
        if not isinstance(item, dict):
            continue
        address_info = cast(dict[str, object], item)
        local = address_info.get("local")
        if (
            address_info.get("family") == "inet"
            and address_info.get("scope") == "global"
            and isinstance(local, str)
            and not IPv4Address(local).is_link_local
        ):
            addresses.append(local)
    preferred = route.get("prefsrc")
    if not isinstance(preferred, str):
        preferred = None
    internal: str | None = (
        preferred if preferred in addresses else addresses[0] if len(addresses) == 1 else None
    )
    if internal is None:
        raise GatewayUnavailable("default-route interface has an ambiguous IPv4 source address")
    return DefaultRoute(route["gateway"], interface, internal)


class NativeGatewayAdapter:
    def __init__(
        self,
        settings: NetworkSettings,
        runner: CommandRunner | None = None,
        *,
        clock: Callable[[], float] = time.time,
        ddns_resolver: Callable[[str], tuple[str, ...]] = resolve_ipv4_records,
    ) -> None:
        self.settings = settings
        self.runner = runner or SubprocessRunner()
        self.clock = clock
        self.ddns_resolver = ddns_resolver
        self.route: DefaultRoute | None = None
        self.selected_protocol: str | None = None

    def discover(self, protocol: str) -> GatewayInfo:
        self.route = default_ipv4_route(self.runner)
        if protocol == "upnp":
            result = self._run_helper(
                self.settings.upnp_client_path,
                ("discover", self.route.gateway, self.route.internal_ipv4),
            )
            return GatewayInfo(
                str(result["gateway"]), str(result["external_ipv4"]), str(result["protocol"])
            )
        return GatewayInfo(self.route.gateway, None, "pcp/natpmp-auto")

    def discover_protocols(self) -> dict[str, object]:
        self.route = default_ipv4_route(self.runner)
        protocol = self.settings.automap_protocol
        pcp_status = "NOT_PROBED_BY_CONFIGURATION" if protocol == "upnp" else "UNAVAILABLE"
        natpmp_status = (
            "NOT_PROBED_BY_CONFIGURATION" if protocol in {"upnp", "pcp"} else "UNAVAILABLE"
        )
        native_selected = "none"
        external_ipv4: str | None = None
        external_ipv4_source: str | None = None

        if protocol != "upnp":
            try:
                capabilities = self._run_helper(
                    self.settings.pcp_client_path,
                    ("discover", self.route.gateway, self.route.internal_ipv4, protocol),
                )
                pcp_status = str(capabilities["pcp"])
                natpmp_status = str(capabilities["natpmp"])
                native_selected = str(capabilities["selected"])
                external_value = capabilities.get("external_ipv4")
                if isinstance(external_value, str):
                    external_ipv4 = external_value
                    external_ipv4_source = (
                        "natpmp" if native_selected == "natpmp" else "pcp-announcement"
                    )
            except GatewayUnavailable:
                pcp_status = "UNAVAILABLE"
                if protocol == "auto":
                    natpmp_status = "UNAVAILABLE"
            except NetworkError:
                pcp_status = "ERROR"
                if protocol == "auto":
                    natpmp_status = "NOT_PROBED_PCP_ERROR"

        try:
            upnp = self._run_helper(
                self.settings.upnp_client_path,
                ("discover", self.route.gateway, self.route.internal_ipv4),
            )
            upnp_status = "PASS"
            if external_ipv4 is None:
                external_ipv4 = str(upnp["external_ipv4"])
                external_ipv4_source = "upnp-igd2"
        except GatewayUnavailable:
            upnp_status = "UNAVAILABLE"
        except NetworkError:
            upnp_status = "ERROR"

        if protocol == "upnp":
            selected = "upnp" if upnp_status == "PASS" else "none"
        elif protocol == "pcp":
            selected = "pcp" if pcp_status == "PASS" else "none"
        elif protocol == "natpmp":
            selected = "natpmp" if natpmp_status == "PASS" else "none"
        else:
            selected = (
                native_selected
                if native_selected in {"pcp", "natpmp"}
                else ("upnp" if upnp_status == "PASS" else "none")
            )

        try:
            ddns_a = self.ddns_resolver(self.settings.external_host)
        except OSError:
            ddns_a = ()
        ddns_match = (
            "UNKNOWN"
            if external_ipv4 is None or not ddns_a
            else "MATCH"
            if external_ipv4 in ddns_a
            else "MISMATCH"
        )
        self.selected_protocol = selected if selected != "none" else None
        return {
            "discovery": "READ_ONLY",
            "gateway": self.route.gateway,
            "interface": self.route.interface,
            "internal_ipv4": self.route.internal_ipv4,
            "protocols": {"PCP": pcp_status, "NAT-PMP": natpmp_status, "UPnP": upnp_status},
            "selected": selected,
            "external_ipv4": external_ipv4,
            "external_ipv4_source": external_ipv4_source,
            "external_ipv4_class": classify_external_ipv4(external_ipv4),
            "possible_cgnat_or_double_nat": classify_external_ipv4(external_ipv4)
            in {"CGNAT", "DOUBLE_NAT_OR_PRIVATE_WAN"},
            "ddns_a": list(ddns_a),
            "ddns_match": ddns_match,
            "mapping_changed": False,
            "firewall_changed": False,
        }

    def ensure_mapping(
        self, entry: PortEntry, lease_seconds: int, existing: dict[str, object] | None
    ) -> MappingLease:
        if self.route is None:
            raise GatewayUnavailable("gateway discovery must run before mapping")
        if self.settings.automap_protocol == "upnp" or (
            existing is not None and existing.get("gateway_protocol") == "upnp-igd2"
        ):
            return self._upnp_mapping(entry, lease_seconds, existing)

        try:
            lease = self._pcp_mapping(entry, lease_seconds, existing)
            self.selected_protocol = lease.gateway_protocol
            return lease
        except GatewayUnavailable:
            if self.settings.automap_protocol != "auto" or existing is not None:
                raise
            lease = self._upnp_mapping(entry, lease_seconds, existing)
            self.selected_protocol = lease.gateway_protocol
            return lease

    def renew_mapping(self, lease: MappingLease, lease_seconds: int) -> MappingLease:
        existing = self._lease_to_document(lease)
        return self.ensure_mapping(self._entry_from_lease(lease), lease_seconds, existing)

    def verify_mapping(self, lease: MappingLease, lease_seconds: int) -> MappingLease:
        if self.route is None:
            self.route = default_ipv4_route(self.runner)
        if lease.gateway_protocol != "upnp-igd2":
            verified = self.renew_mapping(lease, lease_seconds)
            if (
                verified.name != lease.name
                or verified.protocol != lease.protocol
                or verified.internal_port != lease.internal_port
                or verified.external_port != lease.external_port
                or verified.external_ipv4 != lease.external_ipv4
                or verified.gateway_protocol != lease.gateway_protocol
            ):
                raise NetworkError("gateway renewal did not verify the expected mapping")
            return verified

        result = self._run_helper(
            self.settings.upnp_client_path,
            (
                "inspect",
                self.route.gateway,
                self.route.internal_ipv4,
                str(lease.external_port),
                lease.protocol.upper(),
                str(lease.internal_port),
                str(lease_seconds),
                lease.name,
            ),
        )
        if result["status"] != "inspected":
            raise NetworkError("UPnP gateway did not return the expected mapping")
        external_ipv4 = str(result["external_ipv4"])
        if (
            result["gateway"] != self.route.gateway
            or result["external_port"] != lease.external_port
            or result["internal_client"] != self.route.internal_ipv4
            or result["internal_port"] != lease.internal_port
            or result["description"] != f"OrbitChat:{lease.name}"
            or result["transport"] != lease.protocol.upper()
            or result["enabled"] is not True
            or external_ipv4 != lease.external_ipv4
        ):
            raise NetworkError("UPnP gateway mapping did not match the expected owner and target")
        return make_lease(
            self._entry_from_lease(lease),
            lease.gateway_protocol,
            int(result["lease_seconds"]),
            self.clock(),
            external_ipv4=external_ipv4,
            created=False,
            native_state=lease.native_state,
        )

    def delete_mapping(self, lease: MappingLease) -> str:
        if lease.owner != "orbitchat-network-manager-v1" or not lease.owned:
            return "NOT_OWNED"
        if self.route is None:
            self.route = default_ipv4_route(self.runner)
        if lease.gateway_protocol == "upnp-igd2":
            args = (
                "delete",
                self.route.gateway,
                self.route.internal_ipv4,
                str(lease.external_port),
                lease.protocol.upper(),
                str(lease.internal_port),
                lease.name,
            )
            result = self._run_helper(self.settings.upnp_client_path, args)
            return "GET_ABSENT" if result["status"] == "deleted" else "ALREADY_ABSENT"
        nonce = lease.native_state.get("nonce")
        if nonce is None:
            raise NetworkError(f"owned PCP/NAT-PMP mapping {lease.name} has no persisted nonce")
        args = (
            "delete",
            self.route.gateway,
            "natpmp" if lease.gateway_protocol == "natpmp" else "pcp",
            lease.protocol,
            str(lease.internal_port),
            nonce,
        )
        result = self._run_helper(self.settings.pcp_client_path, args)
        return str(result.get("verification", "PROTOCOL_DELETE_ACK"))

    def _pcp_mapping(
        self, entry: PortEntry, lease_seconds: int, existing: dict[str, object] | None
    ) -> MappingLease:
        assert self.route is not None
        native_state_value: Any = existing.get("native_state", {}) if existing else {}
        native_state: dict[str, str] = {}
        if isinstance(native_state_value, dict):
            state_items = cast(dict[object, object], native_state_value)
            native_state = {
                key: value
                for key, value in state_items.items()
                if isinstance(key, str) and isinstance(value, str)
            }
        nonce = native_state.get("nonce")
        if not isinstance(nonce, str) or len(nonce) != 24:
            nonce = secrets.token_hex(12)
        suggested_address = "0.0.0.0"
        if existing:
            old_address = native_state.get("external_ipv4")
            if isinstance(old_address, str):
                suggested_address = old_address
        preference = self.settings.automap_protocol
        if existing:
            prior_protocol = existing.get("gateway_protocol")
            if prior_protocol in {"pcp", "natpmp"}:
                preference = str(prior_protocol)
        result = self._run_helper(
            self.settings.pcp_client_path,
            (
                "map",
                self.route.gateway,
                preference,
                entry.protocol,
                str(entry.internal_port),
                str(lease_seconds),
                nonce,
                suggested_address,
                str(entry.external_port),
            ),
        )
        gateway_protocol = str(result["gateway_protocol"])
        external_port = int(result["external_port"])
        external_address = str(result["external_ipv4"])
        if external_port != entry.external_port:
            raise PortConflict("PCP/NAT-PMP gateway changed the requested external port")
        return (
            make_lease(
                entry,
                gateway_protocol,
                int(result["lease_seconds"]),
                self.clock(),
                external_ipv4=external_address,
                created=existing is None or external_port != entry.external_port,
                native_state={"nonce": nonce, "external_ipv4": external_address},
            )
            if external_port == entry.external_port
            else MappingLease(
                name=entry.name,
                protocol=entry.protocol,
                internal_port=entry.internal_port,
                external_port=external_port,
                external_ipv4=external_address,
                lease_seconds=int(result["lease_seconds"]),
                expires_at=self.clock() + int(result["lease_seconds"]),
                last_renewal=self.clock(),
                renew_at=self.clock() + int(result["lease_seconds"]) * 0.6,
                gateway_protocol=gateway_protocol,
                created_by_prepare=True,
                native_state={"nonce": nonce, "external_ipv4": external_address},
            )
        )

    def _upnp_mapping(
        self, entry: PortEntry, lease_seconds: int, existing: dict[str, object] | None
    ) -> MappingLease:
        assert self.route is not None
        result = self._run_helper(
            self.settings.upnp_client_path,
            (
                "map",
                self.route.gateway,
                self.route.internal_ipv4,
                str(entry.external_port),
                entry.protocol.upper(),
                str(entry.internal_port),
                str(lease_seconds),
                entry.name,
            ),
        )
        if result["gateway"] != self.route.gateway:
            raise NetworkError("UPnP mapping was returned by an unexpected gateway")
        if result["external_port"] != entry.external_port:
            raise PortConflict("UPnP gateway changed the requested external port")
        return make_lease(
            entry,
            str(result["protocol"]),
            int(result["lease_seconds"]),
            self.clock(),
            external_ipv4=str(result["external_ipv4"]),
            created=existing is None and result.get("reused") is not True,
            native_state={"internal_ipv4": self.route.internal_ipv4},
        )

    def _run_helper(self, path: Path, args: tuple[str, ...]) -> dict[str, Any]:
        result = self.runner.run((str(path), *args), timeout=30)
        if result.returncode != 0:
            reason = result.stderr.strip().splitlines()[-1] if result.stderr.strip() else ""
            if reason == "PORT_CONFLICT":
                raise PortConflict(
                    "gateway reports a foreign mapping or the requested port is unavailable"
                )
            if reason in {
                "PCP_NATPMP_GATEWAY_UNAVAILABLE",
                "NO_UPNP_IGD2_AT_DEFAULT_GATEWAY",
            }:
                raise GatewayUnavailable(
                    "no compatible mapping protocol was reachable at the default gateway"
                )
            raise NetworkError(
                f"native mapping helper failed with exit {result.returncode}: {reason or 'unknown'}"
            )
        try:
            payload: Any = json.loads(result.stdout)
        except json.JSONDecodeError as exc:
            raise NetworkError("native mapping helper returned invalid JSON") from exc
        if not isinstance(payload, dict):
            raise NetworkError("native mapping helper returned an unexpected response")
        response = cast(dict[str, Any], payload)
        status = response.get("status")
        if status == "mapped":
            protocol = response.get("gateway_protocol", response.get("protocol"))
            reused = response.get("reused", False)
            if (
                protocol not in {"pcp", "natpmp", "upnp-igd2"}
                or (protocol == "upnp-igd2" and not self._is_ipv4(response.get("gateway")))
                or not self._is_ipv4(response.get("external_ipv4"))
                or not self._is_integer(response.get("external_port"), 1, 65535)
                or not self._is_integer(response.get("lease_seconds"), 1, 86400)
                or not isinstance(reused, bool)
            ):
                raise NetworkError("native mapping helper returned malformed mapping data")
        elif status == "discovered":
            if (
                not self._is_ipv4(response.get("gateway"))
                or not self._is_ipv4(response.get("external_ipv4"))
                or response.get("protocol") != "upnp-igd2"
            ):
                raise NetworkError("native mapping helper returned malformed discovery data")
        elif status == "inspected":
            description = response.get("description")
            if (
                response.get("protocol") != "upnp-igd2"
                or not self._is_ipv4(response.get("gateway"))
                or response.get("transport") not in {"TCP", "UDP"}
                or not self._is_ipv4(response.get("external_ipv4"))
                or not self._is_ipv4(response.get("internal_client"))
                or not self._is_integer(response.get("external_port"), 1, 65535)
                or not self._is_integer(response.get("internal_port"), 1, 65535)
                or not self._is_integer(response.get("lease_seconds"), 1, 86400)
                or response.get("enabled") is not True
                or not isinstance(description, str)
                or not description.startswith("OrbitChat:")
            ):
                raise NetworkError("native mapping helper returned malformed inspection data")
        elif status == "capabilities":
            pcp_status = response.get("pcp")
            natpmp_status = response.get("natpmp")
            selected = response.get("selected")
            external_ipv4 = response.get("external_ipv4")
            if (
                not self._is_ipv4(response.get("gateway"))
                or not self._is_ipv4(response.get("internal_ipv4"))
                or pcp_status
                not in {
                    "PASS",
                    "UNSUPPORTED",
                    "NO_RESPONSE",
                    "MALFORMED_RESPONSE",
                    "LOCAL_ERROR",
                    "REJECTED",
                    "NOT_PROBED_BY_CONFIGURATION",
                }
                or natpmp_status
                not in {
                    "PASS",
                    "NO_RESPONSE",
                    "MALFORMED_RESPONSE",
                    "LOCAL_ERROR",
                    "REJECTED",
                    "NOT_PROBED_BY_CONFIGURATION",
                    "NOT_PROBED_PCP_SUCCEEDED",
                    "NOT_PROBED_PCP_NOT_UNSUPPORTED",
                }
                or selected not in {"pcp", "natpmp", "none"}
                or (external_ipv4 is not None and not self._is_ipv4(external_ipv4))
            ):
                raise NetworkError("native mapping helper returned malformed capability data")
        elif status in {"deleted", "absent"}:
            verification = response.get("verification")
            if verification is not None and verification not in {
                "GET_ABSENT",
                "PROTOCOL_DELETE_ACK",
            }:
                raise NetworkError("native mapping helper returned invalid delete evidence")
        else:
            raise NetworkError("native mapping helper returned an unexpected response")
        return response

    @staticmethod
    def _is_ipv4(value: object) -> bool:
        if not isinstance(value, str):
            return False
        try:
            IPv4Address(value)
        except ValueError:
            return False
        return True

    @staticmethod
    def _is_integer(value: object, minimum: int, maximum: int) -> bool:
        return type(value) is int and minimum <= value <= maximum

    @staticmethod
    def _lease_to_document(lease: MappingLease) -> dict[str, object]:
        return {
            "name": lease.name,
            "protocol": lease.protocol,
            "internal_port": lease.internal_port,
            "external_port": lease.external_port,
            "gateway_protocol": lease.gateway_protocol,
            "native_state": lease.native_state,
        }

    @staticmethod
    def _entry_from_lease(lease: MappingLease) -> PortEntry:
        return PortEntry(
            lease.name,
            lease.protocol,  # type: ignore[arg-type]
            lease.internal_port,
            lease.external_port,
            "OrbitChat managed network listener",
            True,
            "caddy" if lease.protocol == "tcp" else "docker-published",
        )
