"""Read the backend's PyPI inventory into a new snapshot directory."""

from __future__ import annotations

import argparse
import concurrent.futures
import csv
import json
import re
import sys
import tomllib
import urllib.request
from datetime import UTC, datetime
from pathlib import Path

from pip._vendor.packaging.requirements import Requirement
from pip._vendor.packaging.specifiers import SpecifierSet
from pip._vendor.packaging.utils import canonicalize_name
from pip._vendor.packaging.version import Version


def load_pypi_metadata(url: str) -> dict:
    with urllib.request.urlopen(url, timeout=16) as response:
        return json.load(response)


def query(
    name: str,
    group: str,
    constraint: str,
    locked: str,
    production: str,
    python_version: str,
    observed: datetime,
) -> dict[str, str]:
    url = f"https://pypi.org/pypi/{name}/json"
    row = {
        "name": name,
        "group": group,
        "declared": constraint,
        "locked": locked,
        "production": production,
        "latest_stable": "",
        "latest_python_312": "",
        "latest_allowed_py312": "",
        "latest_first_upload": "",
        "source": url,
        "error": "",
    }
    try:
        releases = load_pypi_metadata(url)["releases"]
        available: dict[Version, list[dict]] = {}
        for label, files in releases.items():
            version = Version(label)
            eligible = [
                file
                for file in files
                if not file["yanked"]
                and datetime.fromisoformat(file["upload_time_iso_8601"]) <= observed
            ]
            if not (version.is_prerelease or version.is_devrelease) and eligible:
                available[version] = eligible
        if not available:
            return row
        latest = max(available)
        compatible = [
            version
            for version, files in available.items()
            if any(
                not file["requires_python"]
                or SpecifierSet(file["requires_python"]).contains(python_version)
                for file in files
            )
        ]
        allowed = [version for version in compatible if SpecifierSet(constraint).contains(version)]
        row.update(
            latest_stable=str(latest),
            latest_python_312=str(max(compatible)) if compatible else "",
            latest_allowed_py312=str(max(allowed)) if allowed else "",
            latest_first_upload=min(file["upload_time_iso_8601"] for file in available[latest]),
        )
    except (OSError, ValueError, KeyError) as error:
        row["error"] = type(error).__name__
    return row


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server-dir", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--python-version", required=True, help="Python 3.12 version under review")
    parser.add_argument("--uv-version", help="uv version pinned by this revision's build")
    parser.add_argument("--deployed-versions", type=Path, help="Read-only historical package list")
    parser.add_argument(
        "--output-dir", type=Path, required=True, help="A directory that does not exist"
    )
    args = parser.parse_args(argv)
    if Version(args.python_version).release[:2] != (3, 12):
        parser.error("--python-version must identify Python 3.12")
    output = args.output_dir.resolve()
    try:
        output.mkdir(parents=True, exist_ok=False)
    except FileExistsError:
        print(f"Snapshot directory already exists: {output}", file=sys.stderr)
        return 2

    server = args.server_dir
    project = tomllib.loads((server / "pyproject.toml").read_text(encoding="utf-8-sig"))
    lock = tomllib.loads((server / "uv.lock").read_text(encoding="utf-8-sig"))
    production = {}
    if args.deployed_versions is not None:
        for line in args.deployed_versions.read_text(encoding="utf-8-sig").splitlines():
            if re.fullmatch(r"[a-zA-Z0-9._-]+==[A-Za-z0-9.+_-]+", line):
                name, version = line.split("==")
                production[canonicalize_name(name)] = version

    groups = {}
    for group, dependencies in (
        ("runtime direct", project["project"]["dependencies"]),
        ("dev direct", project["dependency-groups"]["dev"]),
        ("transitive constraint", project["tool"]["uv"]["constraint-dependencies"]),
    ):
        for definition in dependencies:
            requirement = Requirement(definition)
            groups[canonicalize_name(requirement.name)] = (group, str(requirement.specifier))
    for name in (
        "starlette",
        "pydantic",
        "aiohttp",
        "certifi",
        "dnspython",
        "protobuf",
        "livekit-protocol",
        "websockets",
        "filelock",
    ):
        groups.setdefault(name, ("transitive", ""))
    if args.uv_version is not None:
        groups["uv"] = ("build tooling", f"=={args.uv_version}")

    locked = {canonicalize_name(row["name"]): row["version"] for row in lock["package"]}
    observed = datetime.now(UTC)
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        futures = [
            pool.submit(
                query,
                name,
                group,
                declared,
                locked.get(name, ""),
                production.get(name, ""),
                args.python_version,
                observed,
            )
            for name, (group, declared) in sorted(groups.items())
        ]
        results = [future.result() for future in futures]

    with (output / "pypi-releases.json").open("x", encoding="utf-8") as file:
        json.dump(
            {
                "observed_utc": observed.isoformat(),
                "python_version": args.python_version,
                "packages": results,
            },
            file,
            indent=2,
        )
        file.write("\n")
    with (output / "python-zaleznosci.csv").open("x", newline="", encoding="utf-8-sig") as file:
        writer = csv.DictWriter(file, results[0])
        writer.writeheader()
        writer.writerows(results)
    errors = sum(bool(row["error"]) for row in results)
    print(f"Verified {len(results) - errors}/{len(results)} package release histories in {output}")
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
