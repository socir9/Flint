from __future__ import annotations

import argparse

from orbitchat_network.inventory import STATIC_PORT_PLAN, validate_port_plan
from orbitchat_network.render import render_caddy_fragment, render_livekit_yaml


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="orbitchat-network", description="Static production config"
    )
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("validate", help="validate the fixed production port plan")
    commands.add_parser("render-livekit", help="render the fixed LiveKit config")
    commands.add_parser("render-caddy", help="render the Caddy routing fragment")
    arguments = parser.parse_args()

    if arguments.command == "validate":
        validate_port_plan(STATIC_PORT_PLAN)
        print("Static production port plan is valid.")
        return 0
    if arguments.command == "render-livekit":
        print(render_livekit_yaml(), end="")
        return 0
    if arguments.command == "render-caddy":
        print(render_caddy_fragment(), end="")
        return 0
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
