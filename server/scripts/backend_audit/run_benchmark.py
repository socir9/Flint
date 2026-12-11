"""Collect an isolated Compose benchmark and Docker stats in one new run directory."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import threading
from datetime import UTC, datetime
from pathlib import Path
from uuid import uuid4

from summarize_benchmark import summarize_run

METRICS = {
    "http_ms": "Client latency around the full HTTP request",
    "ws_ms": (
        "From POST start to client observation of message.created after HTTP response completion"
    ),
    "ws_replay_ms": "From socket connection start through receipt of expected offline messages",
    "outbox_ms": "occurred_at to published_at for message.created recipients",
    "percentiles": "p50 median; p95 nearest rank, ceil(0.95 * n)",
    "docker": "CPU percent and used memory bytes from Docker stats",
    "docker_sampling": "Completed docker stats query timestamp in host UTC; no concurrent build",
}


def now() -> str:
    return datetime.now(UTC).isoformat()


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def check_output(command: list[str], workspace: Path) -> bytes:
    return subprocess.check_output(command, cwd=workspace, stderr=subprocess.PIPE, timeout=30)


def collect_stats(
    workspace: Path,
    containers: list[str],
    run_id: str,
    interval: float,
    done: threading.Event,
    result: list[int],
    output: Path,
) -> None:
    command = ["docker", "stats", "--no-stream", "--format", "{{json .}}", *containers]
    with (
        (output / "docker-stats.jsonl").open("x", encoding="utf-8") as stdout,
        (output / "docker-stats.stderr.txt").open("xb") as stderr,
    ):
        try:
            while not done.is_set():
                process = subprocess.run(
                    command,
                    cwd=workspace,
                    stdout=subprocess.PIPE,
                    stderr=stderr,
                    check=False,
                    timeout=15,
                )
                if process.returncode:
                    result.append(process.returncode)
                    return
                sampled = now()
                for line in process.stdout.splitlines():
                    row = json.loads(line)
                    row.update(run_id=run_id, observed_utc=sampled)
                    stdout.write(json.dumps(row) + "\n")
                stdout.flush()
                done.wait(interval)
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            stderr.write(f"{type(error).__name__}: {error}\n".encode())
            result.append(1)
            return
    result.append(0)


def compose_environment(
    workspace: Path, compose: list[str], project_name: str
) -> tuple[dict, list[str]]:
    config = json.loads(check_output([*compose, "config", "--format", "json"], workspace))
    services = config["services"]
    api = services["api-test"]
    test = services["backend-test"]
    if (
        not config["networks"]["test"].get("internal")
        or any(
            set(service["networks"]) != {"test"}
            or service.get("ports")
            or service["environment"].get("ORBITCHAT_ENVIRONMENT") != "test"
            for service in (api, test)
        )
        or test["environment"].get("ORBITCHAT_RUN_INTEGRATION") != "1"
    ):
        raise ValueError("Benchmark requires an unexposed Compose test network and test services")
    check_targets = [services[name]["environment"] for name in ("api-test", "backend-test")]
    if any(
        not env["ORBITCHAT_DATABASE_URL"].split("@")[-1].startswith("postgres-test:")
        or not env["ORBITCHAT_REDIS_URL"].startswith("redis://redis-test:")
        or not env["ORBITCHAT_MINIO_ENDPOINT"].startswith("minio-test:")
        for env in check_targets
    ):
        raise ValueError(
            "Compose test services must use local fixture database, Redis, and storage"
        )

    containers = (
        check_output([*compose, "ps", "--status", "running", "-q"], workspace).decode().split()
    )
    if not containers:
        raise ValueError("Start the isolated stack before collecting measurements")
    identity_template = "{{.Name}} {{.Image}}"
    identities = (
        check_output(
            ["docker", "inspect", "--format", identity_template, *containers],
            workspace,
        )
        .decode()
        .splitlines()
    )
    image_ids = dict(line.split() for line in identities)
    if not any(name.startswith(f"/{project_name}-api-test-") for name in image_ids):
        raise ValueError("No disposable api-test service is running in this Compose project")
    benchmark_image = test.get("image", f"{project_name}-backend-test")
    image_ids["benchmark"] = (
        check_output(
            ["docker", "image", "inspect", "--format", "{{.Id}}", benchmark_image],
            workspace,
        )
        .decode()
        .strip()
    )
    image_evidence = {}
    for image_id in sorted(set(image_ids.values())):
        digests = check_output(
            ["docker", "image", "inspect", "--format", "{{json .RepoDigests}}", image_id],
            workspace,
        )
        image_evidence[image_id] = json.loads(digests) or []
    return {
        "container_image_ids": image_ids,
        "image_repo_digests_by_id": image_evidence,
        "configured_images": {name: service.get("image") for name, service in services.items()},
        "resources": {
            name: service.get("deploy", {}).get("resources") for name, service in services.items()
        },
        "isolated_test_network": True,
    }, containers


def run(args: argparse.Namespace) -> int:
    workspace = args.workspace.resolve()
    output = args.output_dir.resolve()
    try:
        output.mkdir(parents=True, exist_ok=False)
    except FileExistsError as error:
        raise ValueError(f"Run directory already exists: {output}") from error

    run_id = uuid4().hex
    operations = (
        args.operations if args.operations is not None else (120 if args.kind == "rest" else 30)
    )
    parameters = {
        "operations": operations,
        "repeats": args.repeats,
        "seed_rows": args.seed_rows,
        "subscribers": args.subscribers,
        "stats_interval_seconds": args.stats_interval,
    }
    compose = ["docker", "compose", "-p", args.project_name]
    for path in args.compose_file:
        compose.extend(("-f", str((workspace / path).resolve())))
    compose.extend(("--profile", "test"))
    probe = "benchmark.py" if args.kind == "rest" else "ws_probe.py"
    source = Path(__file__).resolve().parent
    probe_env = {
        "DISABLE_TELEMETRY": "1",
        "ORBITCHAT_AUDIT_RUN_ID": run_id,
        **{f"ORBITCHAT_AUDIT_{key.upper()}": str(value) for key, value in parameters.items()},
    }

    metadata = {
        "run_id": run_id,
        "kind": args.kind,
        "project": args.project_name,
        "parameters": parameters,
        "metrics": METRICS,
        "docker_stats_exit_code": None,
        "benchmark_exit_code": None,
        "status": "FAILED",
    }
    try:
        metadata.update(
            git_sha=check_output(["git", "rev-parse", "HEAD"], workspace).decode().strip(),
            git_status=check_output(["git", "status", "--porcelain"], workspace)
            .decode()
            .splitlines(),
            git_tracked_diff_sha256=sha256(
                check_output(["git", "diff", "--binary", "HEAD"], workspace)
            ),
            compose_files={
                str(path): sha256((workspace / path).read_bytes()) for path in args.compose_file
            },
            probe_sha256={
                name: sha256((source / name).read_bytes())
                for name in ("benchmark.py", "ws_probe.py", "summarize_benchmark.py")
            },
        )
        config, containers = compose_environment(workspace, compose, args.project_name)
        metadata["configuration"] = config
        command = [
            *compose,
            "run",
            "--rm",
            "--no-deps",
            "--pull",
            "never",
            "-T",
            "-v",
            f"{source}:/audit:ro",
        ]
        for key, value in probe_env.items():
            command.extend(("-e", f"{key}={value}"))
        command.extend(("backend-test", "python", f"/audit/{probe}"))
        metadata["command"] = command
        done = threading.Event()
        result: list[int] = []
        collector = threading.Thread(
            target=collect_stats,
            args=(workspace, containers, run_id, args.stats_interval, done, result, output),
        )
        metadata["started_utc"] = now()
        collector.start()
        try:
            with (
                (output / "benchmark.jsonl").open("xb") as stdout,
                (output / "benchmark.stderr.txt").open("xb") as stderr,
            ):
                try:
                    process = subprocess.run(
                        command,
                        cwd=workspace,
                        stdout=stdout,
                        stderr=stderr,
                        env={**os.environ, "DISABLE_TELEMETRY": "1"},
                        check=False,
                        timeout=args.timeout,
                    )
                    metadata["benchmark_exit_code"] = process.returncode
                except subprocess.TimeoutExpired:
                    metadata["benchmark_exit_code"] = 124
                    stderr.write(b"Benchmark command timed out\n")
        finally:
            done.set()
            collector.join()
            metadata["finished_utc"] = now()
            metadata["docker_stats_exit_code"] = result[0] if result else 1
        (output / "metadata.json").write_text(json.dumps(metadata, indent=2), encoding="utf-8")
        summary = summarize_run(output)
        (output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
        metadata["status"] = "PASS"
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        metadata["error"] = str(error)
        print(f"Run failed; evidence in {output}: {error}")
        return 1
    finally:
        (output / "metadata.json").write_text(
            json.dumps(metadata, indent=2) + "\n", encoding="utf-8"
        )
    print(output / "summary.json")
    return 0


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", type=Path, default=Path.cwd())
    parser.add_argument("--kind", choices=("rest", "ws"), required=True)
    parser.add_argument(
        "--project-name", required=True, help="Name of the isolated Compose project"
    )
    parser.add_argument("--compose-file", type=Path, action="append", required=True)
    parser.add_argument(
        "--output-dir", type=Path, required=True, help="A directory that does not exist"
    )
    parser.add_argument("--operations", type=int, help="Operations per trial: REST 120, WS 30")
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--seed-rows", type=int, default=30000)
    parser.add_argument("--subscribers", type=int, default=1, help="WS live recipients")
    parser.add_argument("--stats-interval", type=float, default=0.5)
    parser.add_argument("--timeout", type=float, default=180)
    args = parser.parse_args()
    if (
        args.repeats < 1
        or args.seed_rows < 6
        or not 1 <= args.subscribers <= 8
        or args.stats_interval <= 0
        or args.timeout <= 0
        or (args.operations is not None and args.operations < 1)
    ):
        parser.error("Use positive parameters, at least 6 seed rows and 1-8 WS subscribers")
    try:
        status = run(args)
    except ValueError as error:
        parser.exit(2, f"{error}\n")
    raise SystemExit(status)


if __name__ == "__main__":
    main()
