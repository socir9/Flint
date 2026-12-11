"""Collect an isolated Compose benchmark and Docker stats in one new run directory."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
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


def validate_test_model(config: dict, project_name: str) -> None:
    services = config["services"]
    api = services["api-test"]
    test = services["backend-test"]
    network = config["networks"]["test"]
    if (
        config["name"] != project_name
        or not network.get("internal")
        or network.get("external")
        or set(config["networks"]) != {"test"}
        or any(
            set(service.get("networks", {})) != {"test"}
            or service.get("network_mode")
            or service.get("ports")
            or service.get("privileged")
            or service.get("external_links")
            or service.get("pid") == "host"
            or service.get("ipc") == "host"
            for service in services.values()
        )
        or any(
            service["environment"].get("ORBITCHAT_ENVIRONMENT") != "test" for service in (api, test)
        )
        or test["environment"].get("ORBITCHAT_RUN_INTEGRATION") != "1"
    ):
        raise ValueError("Audit requires an unexposed Compose test network and test services")

    for name in ("postgres-test", "redis-test", "minio-test"):
        for mount in services[name].get("volumes", []):
            volume = config.get("volumes", {}).get(mount.get("source"), {})
            if (
                mount["type"] != "volume"
                or not volume.get("name")
                or volume.get("external")
                or volume.get("driver", "local") != "local"
                or volume.get("driver_opts")
            ):
                raise ValueError(f"{name} must use a project-owned local fixture volume")

    check_targets = [service["environment"] for service in (api, test)]
    if any(
        not env["ORBITCHAT_DATABASE_URL"].split("@")[-1].startswith("postgres-test:")
        or not env["ORBITCHAT_REDIS_URL"].startswith("redis://redis-test:")
        or not env["ORBITCHAT_MINIO_ENDPOINT"].startswith("minio-test:")
        for env in check_targets
    ):
        raise ValueError(
            "Compose test services must use local fixture database, Redis, and storage"
        )


FIXTURE_SERVICES = {"api-test", "postgres-test", "redis-test", "minio-test", "livekit-test"}


def compose_environment(
    workspace: Path, compose: list[str], project_name: str
) -> tuple[dict, list[str]]:
    config = json.loads(check_output([*compose, "config", "--format", "json"], workspace))
    validate_test_model(config, project_name)
    services = config["services"]
    expected_hashes = dict(
        line.split()
        for line in check_output([*compose, "config", "--hash", "*"], workspace)
        .decode()
        .splitlines()
    )
    network_name = config["networks"]["test"]["name"]
    containers = (
        check_output([*compose, "ps", "--status", "running", "-q"], workspace).decode().split()
    )
    if not containers:
        raise ValueError("Start the isolated stack before collecting measurements")
    running = json.loads(check_output(["docker", "inspect", *containers], workspace))
    declared_image_ids = {
        name: check_output(
            [
                "docker",
                "image",
                "inspect",
                "--format",
                "{{.Id}}",
                services[name].get("image", f"{project_name}-{name}"),
            ],
            workspace,
        )
        .decode()
        .strip()
        for name in sorted(FIXTURE_SERVICES | {"backend-test"})
    }
    image_ids, resources = {}, {}
    counts: dict[str, int] = {}
    fixtures: set[tuple[str, str]] = set()
    for item in running:
        labels = item["Config"]["Labels"]
        service = labels.get("com.docker.compose.service")
        if (
            service not in FIXTURE_SERVICES
            or labels.get("com.docker.compose.project") != project_name
            or not item["State"]["Running"]
        ):
            raise ValueError("The live project is not the expected test stack")
        counts[service] = counts.get(service, 0) + 1
        declared = services[service]
        if item["Image"] != declared_image_ids[service]:
            raise ValueError(f"{service} live image differs from the requested Compose image")
        live_env = dict(entry.split("=", 1) for entry in item["Config"].get("Env", []))
        if labels.get("com.docker.compose.config-hash") != expected_hashes[service] or any(
            live_env.get(key) != value for key, value in declared.get("environment", {}).items()
        ):
            raise ValueError(
                f"{service} live configuration differs from the requested Compose stack"
            )
        host_config = item["HostConfig"]
        networks = item["NetworkSettings"]["Networks"]
        if (
            set(networks) != {network_name}
            or host_config["NetworkMode"] != network_name
            or host_config.get("PortBindings")
            or host_config.get("PublishAllPorts")
            or host_config.get("Privileged")
        ):
            raise ValueError(f"{service} live network is not isolated")
        aliases = set(networks[network_name].get("Aliases") or ())
        if aliases & FIXTURE_SERVICES != {service}:
            raise ValueError(f"{service} live network aliases do not match the test stack")
        if service in {"postgres-test", "redis-test", "minio-test"}:
            mounts = {entry["Destination"]: entry for entry in item["Mounts"]}
            for declared_mount in declared.get("volumes", []):
                key = declared_mount["source"]
                name = config["volumes"][key]["name"]
                mount = mounts.pop(declared_mount["target"], {})
                if mount.get("Type") != "volume" or mount.get("Name") != name:
                    raise ValueError(f"{service} live fixture volume differs from Compose")
                fixtures.add((key, name))
            for mount in mounts.values():
                # Images such as Redis may declare anonymous, Docker-owned volumes.
                # A stale externally supplied volume is never evidence for this run.
                if (
                    mount["Type"] != "volume"
                    or mount.get("Driver") != "local"
                    or not re.fullmatch(r"[a-f0-9]{64}", mount["Name"])
                ):
                    raise ValueError(f"{service} has an unexpected live mount")
                volume = json.loads(
                    check_output(["docker", "volume", "inspect", mount["Name"]], workspace)
                )[0]
                labels = volume.get("Labels") or {}
                if volume.get("Options") or set(labels) - {"com.docker.volume.anonymous"}:
                    raise ValueError(f"{service} has an unexpected named volume")

        image_ids[item["Name"]] = item["Image"]
        resources[item["Name"]] = {
            field: host_config.get(field)
            for field in ("Memory", "NanoCpus", "CpuQuota", "CpuPeriod")
        }

    if set(counts) != FIXTURE_SERVICES or any(
        count != 1 for service, count in counts.items() if service != "api-test"
    ):
        raise ValueError("Expected one running instance of each test dependency and a test API")
    network = json.loads(check_output(["docker", "network", "inspect", network_name], workspace))[0]
    if (
        not network.get("Internal")
        or network["Labels"].get("com.docker.compose.project") != project_name
        or network["Labels"].get("com.docker.compose.network") != "test"
        or set(network["Containers"]) != {item["Id"] for item in running}
    ):
        raise ValueError("The live test network is not internal and exclusive to this project")
    for key, name in sorted(fixtures):
        volume = json.loads(check_output(["docker", "volume", "inspect", name], workspace))[0]
        if (
            volume["Driver"] != "local"
            or volume.get("Options")
            or volume["Labels"].get("com.docker.compose.project") != project_name
            or volume["Labels"].get("com.docker.compose.volume") != key
        ):
            raise ValueError("The live fixture volume is not owned by this project")

    image_ids["benchmark"] = declared_image_ids["backend-test"]
    image_evidence = {}
    image_revisions = {}
    for image_id in sorted(set(image_ids.values())):
        image = json.loads(check_output(["docker", "image", "inspect", image_id], workspace))[0]
        image_evidence[image_id] = image.get("RepoDigests") or []
        labels = image.get("Config", {}).get("Labels") or {}
        image_revisions[image_id] = labels.get("org.opencontainers.image.revision")
    return {
        "container_image_ids": image_ids,
        "declared_image_ids": declared_image_ids,
        "image_repo_digests_by_id": image_evidence,
        "configured_images": {name: service.get("image") for name, service in services.items()},
        "declared_resource_limits": {
            name: service.get("deploy", {}).get("resources") for name, service in services.items()
        },
        "live_resource_limits": resources,
        "image_revisions_by_id": image_revisions,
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
        api_revisions = {
            config["image_revisions_by_id"][image_id]
            for name, image_id in config["container_image_ids"].items()
            if name.startswith(f"/{args.project_name}-api-test-") or name == "benchmark"
        }
        metadata["checkout_revision_matches_image_labels"] = (
            api_revisions == {metadata["git_sha"]} and not metadata["git_status"]
        )
        if api_revisions - {None, metadata["git_sha"]}:
            raise ValueError("Live API or benchmark image was built from another revision")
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
