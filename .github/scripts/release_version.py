"""Version only the checked out release sources. Never modify a shared branch."""
import argparse
import json
from pathlib import Path
import re
import tomllib

PACKAGES = {"screenshare": ".", "orbitchat-update-core": "update-core",
            "orbitchat-update": "update-helper", "orbitchat-release": "release-tool"}
BASE = "https://ghostdrive.zapto.org/native/"


def parse_version(value):
    if not re.fullmatch(r"(?:0|[1-9]\d{0,4})(?:\.(?:0|[1-9]\d{0,4})){2}", value, re.ASCII):
        raise ValueError("Invalid version")
    parts = tuple(map(int, value.split(".")))
    if max(parts) > 65535:
        raise ValueError("Windows resource version overflow")
    return parts


def next_patch(*versions):
    major, minor, patch = max(map(parse_version, versions))
    version = f"{major}.{minor}.{patch+1}"
    parse_version(version)
    return version


def replace_once(text, pattern, replacement):
    result, count = re.subn(pattern, lambda m: m[1]+replacement, text, flags=re.M)
    if count != 1:
        raise ValueError("Expected exactly one release version field")
    return result


def apply_version(repo, version, staging=False):
    root = Path(repo) / "screenshare"
    lock = root / "Cargo.lock"
    data = lock.read_text(encoding="utf-8")
    packages = tomllib.loads(data)["package"]
    edits = {}
    versions = set()
    for name, folder in PACKAGES.items():
        path = root / folder / "Cargo.toml"
        before = path.read_text(encoding="utf-8")
        pkg = tomllib.loads(before)["package"]
        entries = [p for p in packages if p["name"] == name]
        if pkg["name"] != name or len(entries) != 1 or "source" in entries[0] or entries[0]["version"] != pkg["version"]:
            raise ValueError(f"Unexpected desktop package or lock entry for {name}")
        versions.add(pkg["version"])
        prefix = rf'^name = "{name}"\n'
        edits[path] = replace_once(before, rf'({prefix}version = )"[^"]+"', f'"{version}"')
        data = replace_once(data, rf'({prefix}version = )"[^"]+"', f'"{version}"')
    if len(versions) != 1 or parse_version(version) < parse_version(versions.pop()):
        raise ValueError("Inconsistent desktop versions or downgrade")
    edits[lock] = data
    pkgbuild = root / "packaging/PKGBUILD"
    edits[pkgbuild] = replace_once(pkgbuild.read_text(), r"^(pkgver=).+$", version)
    trust = root / "update-core/update-trust.json"
    cfg = json.loads(trust.read_bytes())
    if cfg["source"] != BASE+"flint/" or cfg["profile"] != "private-self-signed":
        raise ValueError("Unexpected trust configuration")
    if staging:
        cfg["source"] = BASE+"staging/flint/"
        edits[trust] = json.dumps(cfg, indent=2)+"\n"
    for path, text in edits.items():
        path.write_text(text, encoding="utf-8", newline="\n")
    print("Desktop build version", version, cfg["source"])


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("version")
    cli.add_argument("mode", choices=["staging", "production"])
    args = cli.parse_args()
    apply_version("flint", args.version, args.mode == "staging")
