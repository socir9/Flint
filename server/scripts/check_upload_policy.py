"""Record local Docker process exits for the attachment policy change.

Uses only the isolated orbitchat-upload012 Compose project. Never connects to production.
Dependencies stay running for inspection; this helper does not remove containers or volumes.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
from datetime import UTC, datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ARTIFACTS = ROOT / "server/docs/verification/artifacts/upload-policy-012"
IMAGE = "orbitchat-backend-native019:test"
ENVIRONMENT = {
    "DISABLE_TELEMETRY": "1",
    "PYTHONPATH": "/workspace/server/src",
    "ORBITCHAT_ENVIRONMENT": "test",
    "ORBITCHAT_RUN_INTEGRATION": "1",
    "ORBITCHAT_DATABASE_URL": "postgresql+asyncpg://test:test-only-not-production@postgres-test:5432/orbitchat_test",
    "ORBITCHAT_REDIS_URL": "redis://redis-test:6379/0",
    "ORBITCHAT_MINIO_ENDPOINT": "minio-test:9000",
    "ORBITCHAT_MINIO_PUBLIC_ENDPOINT": "minio-test:9000",
    "ORBITCHAT_MINIO_ACCESS_KEY": "test",
    "ORBITCHAT_MINIO_SECRET_KEY": "test-only-not-production",
    "ORBITCHAT_LIVEKIT_URL": "http://livekit-test:7880",
    "ORBITCHAT_LIVEKIT_PUBLIC_URL": "ws://livekit-test:7880",
    "ORBITCHAT_LIVEKIT_API_KEY": "devkey",
    "ORBITCHAT_LIVEKIT_API_SECRET": "test-only-livekit-secret-with-32-characters",
    "COVERAGE_FILE": "/artifacts/backend.coverage",
}


def container(command: list[str], *, network: bool = True) -> list[str]:
    args = ["docker", "run", "--rm", "--network", "orbitchat-upload012_test" if network else "none"]
    for source, target in (("server", "/workspace/server"), ("contracts", "/workspace/contracts")):
        args += ["--mount", f"type=bind,source={ROOT / source},target={target},readonly"]
    args += [
        "--mount",
        f"type=bind,source={ARTIFACTS},target=/artifacts",
        "-w",
        "/workspace/server",
    ]
    for key, value in ENVIRONMENT.items():
        args += ["-e", f"{key}={value}"]
    return [*args, IMAGE, *command]


def record(name: str, command: list[str]) -> int:
    start = datetime.now(UTC).isoformat()
    run = subprocess.run(
        command,
        cwd=ROOT,
        env={**os.environ, "DISABLE_TELEMETRY": "1"},
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        check=False,
    )
    output = run.stdout.decode("utf-8", "replace")
    (ARTIFACTS / f"{name}.log").write_text(output, encoding="utf-8")
    manifest = {
        "source": "local-process",
        "host_platform": os.name,
        "execution_platform": "Linux/Docker",
        "command": command,
        "started_at": start,
        "completed_at": datetime.now(UTC).isoformat(),
        "exit_code": run.returncode,
        "log": f"{name}.log",
    }
    (ARTIFACTS / f"{name}.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"{name}: exit {run.returncode}", flush=True)
    print("\n".join(output.splitlines()[-25:]), flush=True)
    return run.returncode


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "checks", nargs="+", choices=["setup", "migration", "focused", "full", "static"]
    )
    parser.add_argument("--label", default="final")
    args = parser.parse_args()
    ARTIFACTS.mkdir(parents=True, exist_ok=True)
    sources = [
        path
        for base in (ROOT / "server/src", ROOT / "server/tests", ROOT / "server/migrations")
        for path in base.rglob("*.py")
    ]
    sources += [
        ROOT / "server/uv.lock",
        ROOT / "server/pyproject.toml",
        ROOT / "contracts/openapi.yaml",
    ]
    (ARTIFACTS / f"{args.label}-source.json").write_text(
        json.dumps(
            {
                str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
                for path in sorted(sources)
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    result = 0
    for check in args.checks:
        if check == "setup":
            commands = [
                (
                    "setup",
                    [
                        "docker",
                        "compose",
                        "-p",
                        "orbitchat-upload012",
                        "-f",
                        "compose.test.yaml",
                        "-f",
                        "server/scripts/upload-policy-test-network.yaml",
                        "up",
                        "-d",
                        "--wait",
                        "postgres-test",
                        "redis-test",
                        "minio-test",
                        "livekit-test",
                    ],
                )
            ]
            commands.append(
                (
                    "storage-init",
                    [
                        "docker",
                        "compose",
                        "-p",
                        "orbitchat-upload012",
                        "-f",
                        "compose.test.yaml",
                        "-f",
                        "server/scripts/upload-policy-test-network.yaml",
                        "run",
                        "--rm",
                        "--no-deps",
                        "minio-init-test",
                    ],
                )
            )
        elif check == "migration":
            commands = [("migration", container(["alembic", "upgrade", "head"]))]
        elif check == "static":
            commands = [
                (
                    "format",
                    container(["ruff", "format", "--check", "--no-cache", "."], network=False),
                ),
                ("lint", container(["ruff", "check", "--no-cache", "."], network=False)),
                ("types", container(["pyright"], network=False)),
                ("migration-check", container(["alembic", "check"])),
            ]
        else:
            command = [
                "python",
                "-m",
                "pytest",
                "-q",
                "-W",
                "error",
                "-p",
                "no:cacheprovider",
                f"--junitxml=/artifacts/{args.label}-{check}-junit.xml",
            ]
            if check == "focused":
                command += [
                    "tests/unit/test_upload_no_scanner.py",
                    "tests/integration/test_upload_no_scanner_api.py",
                    "tests/integration/test_empty_attachment_migration.py",
                ]
            else:
                command += [
                    "--cov=orbitchat",
                    "--cov-branch",
                    "--cov-report=term-missing:skip-covered",
                    f"--cov-report=json:/artifacts/{args.label}-coverage.json",
                    "--cov-fail-under=90",
                ]
            commands = [(check, container(command))]
        for name, command in commands:
            code = record(f"{args.label}-{name}", command)
            if code:
                result = 1
                if check in {"setup", "migration"}:
                    return result
    return result


if __name__ == "__main__":
    raise SystemExit(main())
