from __future__ import annotations

import argparse
import json
import signal
import sys
from threading import Event

from orbitchat_network.firewall import FirewalldAdapter, SubprocessRunner, detect_active_firewall
from orbitchat_network.gateway import NativeGatewayAdapter
from orbitchat_network.inventory import PortEntry, build_inventory_from_env
from orbitchat_network.manager import NetworkError, NetworkManager
from orbitchat_network.render import render_caddy_fragment, render_compose_env, render_livekit_yaml
from orbitchat_network.settings import NetworkSettings


def _manager(settings: NetworkSettings, inventory: tuple[PortEntry, ...] = ()) -> NetworkManager:
    runner = SubprocessRunner()
    return NetworkManager(
        settings,
        NativeGatewayAdapter(settings, runner),
        FirewalldAdapter(runner),
        inventory=inventory,
    )


def _emit(value: object) -> None:
    print(json.dumps(value, indent=2, sort_keys=True))


def _serve(manager: NetworkManager, settings: NetworkSettings) -> int:
    stopped = Event()

    def stop(_signum: int, _frame: object) -> None:
        stopped.set()

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    try:
        while not stopped.is_set():
            current = manager.status()
            if current["automap"] in {"NOT_PREPARED", "BLOCKED"}:
                result = manager.prepare()
                _emit(result)
            try:
                renewed = manager.renew_due()
                if renewed:
                    _emit({"renewed": list(renewed)})
            except NetworkError as exc:
                print(f"network lease renewal failed: {exc}", file=sys.stderr)
                if settings.automap_required:
                    raise
            stopped.wait(30)
    finally:
        manager.release()
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(prog="orbitchat-network")
    commands = parser.add_subparsers(dest="command", required=True)
    command_names = (
        "prepare",
        "status",
        "discover",
        "release",
        "serve",
        "router-smoke",
        "render-livekit",
        "render-caddy",
        "render-compose-env",
    )
    for name in command_names:
        commands.add_parser(name)
    arguments = parser.parse_args()

    if arguments.command == "render-livekit":
        print(render_livekit_yaml(build_inventory_from_env()), end="")
        return 0
    if arguments.command == "render-caddy":
        print(render_caddy_fragment(build_inventory_from_env()), end="")
        return 0
    if arguments.command == "render-compose-env":
        print(render_compose_env(build_inventory_from_env()), end="")
        return 0

    settings = NetworkSettings.from_env()
    if arguments.command in {"status", "discover"}:
        runner = SubprocessRunner()
        gateway = NativeGatewayAdapter(settings, runner)
        try:
            result = gateway.discover_protocols()
            result["firewall_detected"] = detect_active_firewall(runner)
            if arguments.command == "status":
                result["saved_state"] = NetworkManager(
                    settings, gateway, FirewalldAdapter(runner), inventory=()
                ).status()
            _emit(result)
            return 0
        except (NetworkError, OSError, ValueError) as exc:
            print(f"read-only discovery failed: {exc}", file=sys.stderr)
            return 1

    inventory = build_inventory_from_env() if settings.automap_enabled else ()
    manager = _manager(settings, inventory)
    try:
        if arguments.command == "prepare":
            result = manager.prepare()
            _emit(result)
            blocked_required = (
                settings.automap_required and result["automap"] != "LOCAL_MAPPING_PASS"
            )
            return 1 if blocked_required else 0
        if arguments.command == "release":
            _emit({"released": list(manager.release())})
            return 0
        if arguments.command == "router-smoke":
            _emit(manager.router_smoke())
            return 0
        if arguments.command == "serve":
            return _serve(manager, settings)
    except (NetworkError, OSError, ValueError) as exc:
        print(f"network operation failed: {exc}", file=sys.stderr)
        return 1
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
