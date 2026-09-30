from __future__ import annotations

import json
import re
import subprocess
import time
from collections.abc import Callable
from contextlib import suppress
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Protocol, cast

from orbitchat_network.inventory import PortEntry, validate_inventory
from orbitchat_network.manager import FirewallLease, NetworkError


@dataclass(frozen=True, slots=True)
class CommandResult:
    returncode: int
    stdout: str
    stderr: str


class CommandRunner(Protocol):
    def run(self, args: tuple[str, ...], timeout: float = 10.0) -> CommandResult: ...


class SubprocessRunner:
    def run(self, args: tuple[str, ...], timeout: float = 10.0) -> CommandResult:
        try:
            result = subprocess.run(
                args,
                check=False,
                capture_output=True,
                text=True,
                timeout=timeout,
            )
        except FileNotFoundError:
            return CommandResult(127, "", "")
        except (OSError, subprocess.TimeoutExpired) as exc:
            raise NetworkError(f"command failed: {Path(args[0]).name}") from exc
        return CommandResult(result.returncode, result.stdout, result.stderr)


def detect_active_firewall(runner: CommandRunner | None = None) -> str:
    command_runner = runner or SubprocessRunner()
    firewalld = command_runner.run(("firewall-cmd", "--state"))
    if firewalld.returncode == 0 and firewalld.stdout.strip() == "running":
        ufw = command_runner.run(("ufw", "status"))
        if ufw.returncode == 0 and "Status: active" in ufw.stdout:
            return "multiple:firewalld,ufw"
        return "firewalld"

    ufw = command_runner.run(("ufw", "status"))
    if ufw.returncode == 0 and "Status: active" in ufw.stdout:
        return "ufw"

    nft = command_runner.run(("nft", "list", "ruleset"))
    if nft.returncode == 0 and nft.stdout.strip():
        return "nftables"
    return "none"


class FirewalldAdapter:
    def __init__(
        self,
        runner: CommandRunner | None = None,
        *,
        clock: Callable[[], float] = time.time,
        family: str = "ipv4",
    ) -> None:
        if family not in {"ipv4", "ipv6"}:
            raise ValueError("firewall family must be ipv4 or ipv6")
        self.runner = runner or SubprocessRunner()
        self.clock = clock
        self.family = family
        self.zone: str | None = None

    def detect(self) -> str:
        detected = detect_active_firewall(self.runner)
        if detected != "firewalld":
            raise NetworkError(f"active firewall {detected!r} is not supported for managed rules")
        return detected

    def ensure_rules(
        self, entries: tuple[PortEntry, ...], lease_seconds: int
    ) -> tuple[FirewallLease, ...]:
        try:
            validate_inventory(entries)
        except ValueError as exc:
            raise NetworkError(f"firewall inventory conflicts with host ownership: {exc}") from exc
        entries = tuple(entry for entry in entries if entry.network_managed)
        self.detect()
        self._resolve_zone()
        leases: list[FirewallLease] = []
        try:
            for entry in entries:
                rule = self._rule(entry)
                created = self._install_rule(rule, entry, lease_seconds)
                leases.append(
                    FirewallLease(
                        name=f"{self.family}:{entry.name}",
                        protocol=entry.protocol,
                        external_port=entry.external_port,
                        expires_at=self.clock() + lease_seconds,
                        created_by_prepare=created,
                    )
                )
        except NetworkError:
            for lease in reversed(leases):
                if lease.created_by_prepare:
                    with suppress(NetworkError):
                        self.delete_rule(lease)
            raise
        return tuple(leases)

    def renew_rules(self, leases: tuple[FirewallLease, ...], lease_seconds: int) -> None:
        self.detect()
        self._resolve_zone()
        for lease in leases:
            if lease.owner != "orbitchat-network-manager-v1" or not lease.owned:
                continue
            entry = PortEntry(
                name=lease.name.split(":", 1)[-1],
                protocol=lease.protocol,  # type: ignore[arg-type]
                internal_port=lease.external_port,
                external_port=lease.external_port,
                purpose="OrbitChat firewall lease renewal",
                required=True,
                exposure="caddy",
            )
            rule = self._rule(entry)
            self._assert_no_foreign_port_rule(rule, entry)
            self._remove_exact(rule)
            self._assert_no_foreign_port_rule(rule, entry)
            self._add_exact(rule, lease_seconds)

    def delete_rule(self, lease: FirewallLease) -> None:
        if lease.owner != "orbitchat-network-manager-v1" or not lease.owned:
            return
        self.detect()
        self._resolve_zone()
        entry = PortEntry(
            name=lease.name.split(":", 1)[-1],
            protocol=lease.protocol,  # type: ignore[arg-type]
            internal_port=lease.external_port,
            external_port=lease.external_port,
            purpose="OrbitChat firewall lease cleanup",
            required=True,
            exposure="caddy",
        )
        self._remove_exact(self._rule(entry))

    def _resolve_zone(self) -> None:
        route = self.runner.run(("ip", "-j", "route", "show", "default"))
        if route.returncode != 0:
            raise NetworkError("cannot identify the active host route for firewalld")
        try:
            routes: Any = json.loads(route.stdout)
        except json.JSONDecodeError as exc:
            raise NetworkError("host route query returned invalid JSON") from exc
        if not isinstance(routes, list):
            raise NetworkError("host route output must be a JSON array")
        route_items = cast(list[object], routes)
        interface: str | None = None
        for item in route_items:
            if not isinstance(item, dict):
                continue
            route_item = cast(dict[str, object], item)
            device = route_item.get("dev")
            if isinstance(device, str):
                interface = device
                break
        if not isinstance(interface, str):
            raise NetworkError("no default-route interface was found")
        zone = self.runner.run(("firewall-cmd", f"--get-zone-of-interface={interface}"))
        if zone.returncode != 0 or not zone.stdout.strip():
            raise NetworkError("cannot resolve the firewalld zone for the default-route interface")
        self.zone = zone.stdout.strip()

    def _rule(self, entry: PortEntry) -> str:
        return (
            f'rule family="{self.family}" port port="{entry.external_port}" '
            f'protocol="{entry.protocol}" log prefix="OrbitChat:{entry.name}" '
            'level="info" limit value="1/m" accept'
        )

    def _install_rule(self, rule: str, entry: PortEntry, lease_seconds: int) -> bool:
        assert self.zone is not None
        existing_port = self.runner.run(
            (
                "firewall-cmd",
                f"--zone={self.zone}",
                f"--query-port={entry.external_port}/{entry.protocol}",
            )
        )
        if existing_port.returncode == 0:
            raise NetworkError(
                f"foreign firewalld port rule conflicts with {entry.protocol}/{entry.external_port}"
            )
        if existing_port.returncode not in {1}:
            raise NetworkError("could not inspect the firewalld port rules")

        self._assert_no_foreign_port_rule(rule, entry)
        existing_rule = self._query_exact(rule)
        if existing_rule:
            self._remove_exact(rule)
        self._assert_no_foreign_port_rule(rule, entry)
        self._add_exact(rule, lease_seconds)
        return not existing_rule

    def _assert_no_foreign_port_rule(self, expected_rule: str, entry: PortEntry) -> None:
        assert self.zone is not None
        result = self.runner.run(("firewall-cmd", f"--zone={self.zone}", "--list-rich-rules"))
        if result.returncode != 0:
            raise NetworkError("could not inspect firewalld rich rules for port ownership")

        for rule in result.stdout.splitlines():
            if not rule.strip() or rule == expected_rule:
                continue
            destination = re.search(r"(?:^|\s)port\s+port=\"([^\"]+)\"", rule)
            if destination is None:
                if re.search(r"(?:^|\s)port\s+port=", rule):
                    raise NetworkError("could not safely parse a firewalld rich-rule port")
                continue
            protocol_match = re.search(r"\bprotocol=\"([^\"]+)\"", rule)
            if protocol_match is None:
                raise NetworkError("could not safely determine a firewalld rich-rule protocol")
            if protocol_match.group(1) != entry.protocol:
                continue
            port_spec = destination.group(1)
            range_match = re.fullmatch(r"(\d+)(?:-(\d+))?", port_spec)
            if range_match is None:
                raise NetworkError("could not safely parse a firewalld rich-rule port range")
            first_port = int(range_match.group(1))
            last_port = int(range_match.group(2) or range_match.group(1))
            if not 1 <= first_port <= last_port <= 65535:
                raise NetworkError("firewalld returned an invalid rich-rule port range")
            if first_port <= entry.external_port <= last_port:
                raise NetworkError(
                    f"foreign firewalld rich rule conflicts with "
                    f"{entry.protocol}/{entry.external_port}"
                )

    def _query_exact(self, rule: str) -> bool:
        assert self.zone is not None
        result = self.runner.run(
            ("firewall-cmd", f"--zone={self.zone}", f"--query-rich-rule={rule}")
        )
        if result.returncode == 0:
            return True
        if result.returncode == 1:
            return False
        raise NetworkError("could not query the OrbitChat-owned firewalld rich rule")

    def _add_exact(self, rule: str, lease_seconds: int) -> None:
        assert self.zone is not None
        if not 120 <= lease_seconds <= 86400:
            raise NetworkError("firewalld lease must be finite and within supported bounds")
        result = self.runner.run(
            (
                "firewall-cmd",
                f"--zone={self.zone}",
                f"--add-rich-rule={rule}",
                f"--timeout={lease_seconds}s",
            )
        )
        if result.returncode != 0:
            raise NetworkError("firewalld refused the OrbitChat-owned runtime rule")

    def _remove_exact(self, rule: str) -> None:
        assert self.zone is not None
        if not self._query_exact(rule):
            return
        result = self.runner.run(
            ("firewall-cmd", f"--zone={self.zone}", f"--remove-rich-rule={rule}")
        )
        if result.returncode != 0:
            raise NetworkError("could not remove the exact OrbitChat-owned firewalld rule")
