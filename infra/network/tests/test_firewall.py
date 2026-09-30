from __future__ import annotations

import json

import pytest

from orbitchat_network.firewall import CommandResult, FirewalldAdapter, detect_active_firewall
from orbitchat_network.inventory import PortEntry
from orbitchat_network.manager import FirewallLease, NetworkError

ENTRY = PortEntry(
    "test-listener", "tcp", 62020, 62020, "synthetic test listener", True, "docker-published"
)


class FakeCommandRunner:
    def __init__(
        self,
        *,
        active: str = "firewalld",
        foreign_port: bool = False,
        fail_port: int | None = None,
    ) -> None:
        self.active = active
        self.foreign_port = foreign_port
        self.fail_port = fail_port
        self.rules: set[str] = set()
        self.commands: list[tuple[str, ...]] = []

    def run(self, args: tuple[str, ...], timeout: float = 10.0) -> CommandResult:
        self.commands.append(args)
        if args == ("firewall-cmd", "--state"):
            return (
                CommandResult(0, "running\n", "")
                if self.active == "firewalld"
                else CommandResult(252, "", "")
            )
        if args == ("ufw", "status"):
            text = "Status: active\n" if self.active == "ufw" else "Status: inactive\n"
            return CommandResult(0, text, "")
        if args == ("nft", "list", "ruleset"):
            text = "table inet filter {}\n" if self.active == "nftables" else ""
            return CommandResult(0, text, "")
        if args == ("ip", "-j", "route", "show", "default"):
            return CommandResult(0, json.dumps([{"dev": "eth0", "gateway": "192.168.1.1"}]), "")
        if args == ("firewall-cmd", "--get-zone-of-interface=eth0"):
            return CommandResult(0, "public\n", "")
        if args[:2] == ("firewall-cmd", "--zone=public") and args[2].startswith("--query-port="):
            return CommandResult(
                0 if self.foreign_port else 1, "yes\n" if self.foreign_port else "no\n", ""
            )
        if args == ("firewall-cmd", "--zone=public", "--list-rich-rules"):
            return CommandResult(0, "\n".join(sorted(self.rules)), "")
        if args[:2] == ("firewall-cmd", "--zone=public") and args[2].startswith(
            "--query-rich-rule="
        ):
            rule = args[2].split("=", 1)[1]
            present = rule in self.rules
            return CommandResult(0 if present else 1, "yes\n" if present else "no\n", "")
        if args[:2] == ("firewall-cmd", "--zone=public") and args[2].startswith("--add-rich-rule="):
            if self.fail_port is not None and f'port="{self.fail_port}"' in args[2]:
                return CommandResult(13, "", "injected failure")
            self.rules.add(args[2].split("=", 1)[1])
            return CommandResult(0, "success\n", "")
        if args[:2] == ("firewall-cmd", "--zone=public") and args[2].startswith(
            "--remove-rich-rule="
        ):
            self.rules.discard(args[2].split("=", 1)[1])
            return CommandResult(0, "success\n", "")
        return CommandResult(127, "", "")


def test_detect_selects_only_the_active_firewall_manager() -> None:
    assert detect_active_firewall(FakeCommandRunner(active="firewalld")) == "firewalld"
    assert detect_active_firewall(FakeCommandRunner(active="ufw")) == "ufw"
    assert detect_active_firewall(FakeCommandRunner(active="nftables")) == "nftables"


@pytest.mark.parametrize("active", ["ufw", "nftables", "none"])
def test_unsupported_firewall_is_not_mutated(active: str) -> None:
    runner = FakeCommandRunner(active=active)
    adapter = FirewalldAdapter(runner)

    with pytest.raises(NetworkError, match="not supported"):
        adapter.ensure_rules((ENTRY,), 900)

    assert runner.rules == set()
    assert not any(
        "--add-rich-rule" in arg or "--remove-rich-rule" in arg
        for call in runner.commands
        for arg in call
    )


def test_owned_rich_rule_has_a_finite_timeout_and_no_permanent_change() -> None:
    runner = FakeCommandRunner()
    adapter = FirewalldAdapter(runner, clock=lambda: 1000)

    leases = adapter.ensure_rules((ENTRY,), 900)

    add_call = next(
        call for call in runner.commands if any(arg.startswith("--add-rich-rule=") for arg in call)
    )
    assert "--timeout=900s" in add_call
    assert "--permanent" not in add_call
    assert "OrbitChat:test-listener" in add_call[2]
    assert leases[0].owner == "orbitchat-network-manager-v1"
    assert leases[0].expires_at == 1900
    assert leases[0].created_by_prepare


def test_exact_existing_orbitchat_rule_is_reused_not_owned_by_this_attempt() -> None:
    runner = FakeCommandRunner()
    adapter = FirewalldAdapter(runner)
    first = adapter.ensure_rules((ENTRY,), 900)[0]
    repeated = adapter.ensure_rules((ENTRY,), 900)[0]

    assert first.created_by_prepare
    assert repeated.created_by_prepare is False
    assert len(runner.rules) == 1


def test_partial_firewall_setup_rolls_back_only_new_rules() -> None:
    second = PortEntry(
        "livekit-tcp-test", "tcp", 62021, 62021, "LiveKit test", True, "docker-published"
    )
    runner = FakeCommandRunner(fail_port=62021)
    adapter = FirewalldAdapter(runner)

    with pytest.raises(NetworkError, match="refused"):
        adapter.ensure_rules((ENTRY, second), 900)

    assert runner.rules == set()


def test_foreign_firewalld_port_conflict_is_left_untouched() -> None:
    runner = FakeCommandRunner(foreign_port=True)
    adapter = FirewalldAdapter(runner)

    with pytest.raises(NetworkError, match="foreign firewalld port rule"):
        adapter.ensure_rules((ENTRY,), 900)

    assert runner.rules == set()
    assert not any(arg.startswith("--add-rich-rule=") for call in runner.commands for arg in call)


def test_overlapping_foreign_rich_rule_is_left_untouched() -> None:
    runner = FakeCommandRunner()
    foreign_rule = (
        'rule family="ipv4" port port="62010-62030" protocol="tcp" '
        'log prefix="Matrix:livekit" level="info" accept'
    )
    runner.rules.add(foreign_rule)
    adapter = FirewalldAdapter(runner)

    with pytest.raises(NetworkError, match="foreign firewalld rich rule conflicts"):
        adapter.ensure_rules((ENTRY,), 900)

    assert runner.rules == {foreign_rule}
    assert not any(arg.startswith("--add-rich-rule=") for call in runner.commands for arg in call)


def test_release_removes_only_the_exact_owned_rule() -> None:
    runner = FakeCommandRunner()
    adapter = FirewalldAdapter(runner)
    lease = adapter.ensure_rules((ENTRY,), 900)[0]
    adapter.delete_rule(lease)

    assert runner.rules == set()
    remove_call = next(
        call
        for call in runner.commands
        if any(arg.startswith("--remove-rich-rule=") for arg in call)
    )
    assert "OrbitChat:test-listener" in remove_call[2]


def test_foreign_or_unowned_lease_is_never_removed() -> None:
    runner = FakeCommandRunner()
    adapter = FirewalldAdapter(runner)
    foreign = FirewallLease("foreign", "tcp", 22, 2000, owner="other", owned=True)

    adapter.delete_rule(foreign)

    assert runner.commands == []


def test_firewall_rejects_foreign_matrix_port_before_any_command() -> None:
    runner = FakeCommandRunner()
    adapter = FirewalldAdapter(runner)
    occupied = PortEntry(
        "livekit-tcp-fallback", "tcp", 7881, 7881, "Matrix LiveKit", True, "docker-published"
    )

    with pytest.raises(NetworkError, match="matrix-livekit-1 owns TCP/7881"):
        adapter.ensure_rules((occupied,), 900)

    assert runner.commands == []
