#!/usr/bin/env python3
"""Compute and apply a monotonic Flint desktop release version."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
from urllib.request import Request, urlopen


SEMVER = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")
DESKTOP_PACKAGES = {
    "screenshare": "screenshare/Cargo.toml",
    "orbitchat-update-core": "screenshare/update-core/Cargo.toml",
    "orbitchat-update": "screenshare/update-helper/Cargo.toml",
    "orbitchat-release": "screenshare/release-tool/Cargo.toml",
}


def parse_version(value: str) -> tuple[int, int, int]:
    match = SEMVER.fullmatch(value)
    if not match:
        raise ValueError(f"Invalid semantic version: {value}")
    return tuple(map(int, match.groups()))


def next_patch(current: str, production: str) -> str:
    base = max(parse_version(current), parse_version(production))
    return f"{base[0]}.{base[1]}.{base[2] + 1}"


def read_package_version(path: Path) -> str:
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"\s*$', path.read_text(encoding="utf-8"))
    if not match:
        raise ValueError(f"Missing version in {path}")
    parse_version(match.group(1))
    return match.group(1)


def read_production_version(url: str) -> str:
    request = Request(url, headers={"Accept": "application/json", "User-Agent": "flint-release-version"})
    with urlopen(request, timeout=30) as response:
        value = json.load(response)
    version = value.get("payload", {}).get("releaseVersion")
    if not isinstance(version, str):
        raise ValueError("Production native manifest has no releaseVersion")
    parse_version(version)
    return version


def apply_version(repo: Path, version: str) -> list[str]:
    parse_version(version)
    changed: list[str] = []
    for package, relative in DESKTOP_PACKAGES.items():
        path = repo / relative
        before = path.read_text(encoding="utf-8")
        after, count = re.subn(
            r'(?m)^(version\s*=\s*)"[^"]+"\s*$',
            rf'\1"{version}"',
            before,
            count=1,
        )
        if count != 1:
            raise ValueError(f"Could not update {package} version in {relative}")
        if after != before:
            path.write_text(after, encoding="utf-8", newline="")
            changed.append(relative)

    lock = repo / "screenshare/Cargo.lock"
    before = lock.read_text(encoding="utf-8")
    pattern = r'(?ms)(^name\s*=\s*"(?:screenshare|orbitchat-update-core|orbitchat-update|orbitchat-release)"\s*\nversion\s*=\s*)"[^"]+"'
    after, count = re.subn(pattern, rf'\1"{version}"', before)
    if count != len(DESKTOP_PACKAGES):
        raise ValueError(f"Expected {len(DESKTOP_PACKAGES)} desktop lock entries, found {count}")
    if after != before:
        lock.write_text(after, encoding="utf-8", newline="")
        changed.append("screenshare/Cargo.lock")
    return changed


def main() -> None:
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    next_parser = sub.add_parser("next")
    next_parser.add_argument("--cargo-file", type=Path, required=True)
    next_parser.add_argument("--feed-url", required=True)
    apply_parser = sub.add_parser("apply")
    apply_parser.add_argument("--repo", type=Path, required=True)
    apply_parser.add_argument("--version", required=True)
    args = parser.parse_args()
    if args.command == "next":
        current = read_package_version(args.cargo_file)
        production = read_production_version(args.feed_url)
        print(json.dumps({"current": current, "production": production, "next": next_patch(current, production)}))
    else:
        print(json.dumps({"version": args.version, "changed": apply_version(args.repo, args.version)}))


if __name__ == "__main__":
    main()
