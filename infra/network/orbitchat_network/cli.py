from __future__ import annotations

import argparse
import json
import signal
import sys
from threading import Event

from orbitchat_network.firewall import FirewalldAdapter, SubprocessRunner
from orbitchat_network.gateway import NativeGatewayAdapter
from orbitchat_network.manager import NetworkError, NetworkManager
from orbitchat_network.render import render_caddy_fragment, render_compose_env, render_livekit_yaml
from orbitchat_network.settings import NetworkSettings


def _manager(settings: NetworkSettings) -> NetworkManager:
    runner = SubprocessRunner()
    return NetworkManager(
        settings,
        NativeGatewayAdapter(settings, runner),
        FirewalldAdapter(runner),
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
        print(render_livekit_yaml(), end="")
        return 0
    if arguments.command == "render-caddy":
        print(render_caddy_fragment(), end="")
        return 0
    if arguments.command == "render-compose-env":
        print(render_compose_env(), end="")
        return 0

    settings = NetworkSettings.from_env()
    manager = _manager(settings)
    try:
        if arguments.command == "status":
            _emit(manager.status())
            return 0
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
