"""Collect an isolated Compose benchmark and Docker stats in one new run directory."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import threading
from datetime import UTC, datetime, timedelta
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
                rows = [json.loads(line) for line in process.stdout.splitlines()]
                if len(rows) != len(containers) or {row.get("Container") for row in rows} != set(
                    containers
                ):
                    stderr.write(
                        b"Docker stats did not identify every expected fixture container.\n"
                    )
                    result.append(1)
                    return
                for row in rows:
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
REVISION_LABEL = "org.opencontainers.image.revision"
RUN_LABEL = "io.orbitchat.audit.run"
SOURCE_LABEL = "io.orbitchat.audit.source"
DNS_OVERRIDES = ("extra_hosts", "dns", "dns_search", "dns_opt", "links")
DOCKER_DNS_OVERRIDES = ("ExtraHosts", "Dns", "DnsSearch", "DnsOptions", "Links")
MUTATING_EVENTS = {
    "create",
    "destroy",
    "start",
    "stop",
    "die",
    "restart",
    "kill",
    "oom",
    "pause",
    "unpause",
    "rename",
    "update",
}


def configuration_sha256(value: object) -> str:
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def container_environment(container: dict) -> dict[str, str]:
    return dict(entry.split("=", 1) for entry in container["Config"].get("Env", []))


def mount_source(path: str) -> str:
    # Docker Desktop may represent Windows bind sources under its Linux VM mount prefix.
    path = path.replace("\\", "/")
    match = re.fullmatch(r"/(?:run/desktop/mnt/host|host_mnt)/([A-Za-z])/(.*)", path)
    if match:
        path = f"{match[1]}:/{match[2]}"
    return path.casefold() if re.match(r"^[A-Za-z]:/", path) else path


def benchmark_source_model(services: dict) -> list[dict]:
    for service_name in ("api-test", "backend-test"):
        service = services[service_name]
        if (
            any(
                service.get(key)
                for key in ("entrypoint", "working_dir", "volumes_from", "tmpfs", *DNS_OVERRIDES)
            )
            or service.get("command") is not None
            or any(
                not name.startswith("ORBITCHAT_") and name != "DISABLE_TELEMETRY"
                for name in service.get("environment", {})
            )
        ):
            raise ValueError(f"{service_name} must execute the code from its declared image")
    if services["api-test"].get("volumes"):
        raise ValueError("api-test may not mount files over the benchmarked image")
    mounts = []
    for mount in services["backend-test"].get("volumes", []):
        if mount["type"] != "bind" or mount["target"] not in {"/contracts", "/artifacts"}:
            raise ValueError("backend-test has an unexpected mount")
        mounts.append(
            {
                "source": mount_source(mount["source"]),
                "target": mount["target"],
                "read_only": mount.get("read_only", False),
            }
        )
    return mounts


def compose_environment(
    workspace: Path, compose: list[str], project_name: str, *, benchmark: bool = False
) -> tuple[dict, list[str]]:
    config = json.loads(check_output([*compose, "config", "--format", "json"], workspace))
    validate_test_model(config, project_name)
    services = config["services"]
    probe_mounts = benchmark_source_model(services) if benchmark else []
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
    image_ids, resources, fixture_containers = {}, {}, {}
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
        fixture_containers[item["Name"]] = {
            "id": item["Id"],
            "service": service,
            "image_id": item["Image"],
            "started_at": item["State"].get("StartedAt"),
            "restart_count": item.get("RestartCount"),
            "addresses": sorted(
                address
                for key in ("IPAddress", "GlobalIPv6Address")
                if (address := networks[network_name].get(key))
            ),
            "configuration_sha256": configuration_sha256(
                [item["Config"], host_config, item["Mounts"], networks]
            ),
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

    images = {
        image_id: json.loads(check_output(["docker", "image", "inspect", image_id], workspace))[0]
        for image_id in sorted(set(declared_image_ids.values()))
    }
    evidence = {
        "container_image_ids": image_ids,
        "declared_image_ids": declared_image_ids,
        "image_repo_digests_by_id": {
            image_id: image.get("RepoDigests") or [] for image_id, image in images.items()
        },
        "configured_images": {name: service.get("image") for name, service in services.items()},
        "declared_resource_limits": {
            name: service.get("deploy", {}).get("resources") for name, service in services.items()
        },
        "live_resource_limits": resources,
        "image_revisions_by_id": {
            image_id: (image["Config"].get("Labels") or {}).get(REVISION_LABEL)
            for image_id, image in images.items()
        },
        "fixture_containers": fixture_containers,
        "network_identity": {"name": network_name, "id": network.get("Id")},
        "isolated_test_network": True,
    }
    if benchmark:

        def image_environment(name: str) -> dict[str, str]:
            return (
                container_environment(images[declared_image_ids[name]])
                | services[name]["environment"]
            )

        for api in (
            item for item in running if fixture_containers[item["Name"]]["service"] == "api-test"
        ):
            default = images[api["Image"]]["Config"]
            if (
                api["Mounts"]
                or container_environment(api) != image_environment("api-test")
                or any(api["HostConfig"].get(key) for key in DOCKER_DNS_OVERRIDES)
                or any(
                    api["Config"].get(key) != default.get(key)
                    for key in ("Cmd", "Entrypoint", "WorkingDir")
                )
            ):
                raise ValueError("api-test effective execution differs from its image")
        probe_defaults = images[declared_image_ids["backend-test"]]["Config"]
        evidence["probe_service"] = {
            "environment_sha256": configuration_sha256(
                {
                    key: value
                    for key, value in image_environment("backend-test").items()
                    if key != "DISABLE_TELEMETRY"
                }
            ),
            "mounts": probe_mounts,
            "entrypoint": probe_defaults.get("Entrypoint"),
            "working_dir": probe_defaults.get("WorkingDir", ""),
        }
    return evidence, containers


def audit_events(workspace: Path, probe: dict, fixture: dict) -> dict:
    state = probe["State"]
    since = datetime.fromisoformat(state["StartedAt"]) - timedelta(seconds=1)
    finished = datetime.fromisoformat(state["FinishedAt"])
    until = finished + timedelta(seconds=1)
    command = [
        "docker",
        "events",
        "--since",
        since.isoformat(),
        "--until",
        until.isoformat(),
        "--filter",
        "type=container",
        "--filter",
        "type=network",
        "--format",
        "{{json .}}",
    ]
    for action in sorted(MUTATING_EVENTS | {"connect", "disconnect", "remove"}):
        command.extend(("--filter", f"event={action}"))
    feed = check_output(command, workspace)
    labels = probe["Config"]["Labels"]
    relevant = []
    fixture_ids = {row["id"] for row in fixture["fixture_containers"].values()}
    network_id = fixture["network_identity"]["id"]
    for line in feed.splitlines():
        event = json.loads(line)
        actor_id = event["Actor"]["ID"]
        attrs = event["Actor"]["Attributes"]
        kind = event["Type"]
        action = event["Action"]
        belongs = actor_id == probe["Id"] or actor_id in fixture_ids
        if (
            kind == "container"
            and action in MUTATING_EVENTS
            and (
                belongs
                or attrs.get("com.docker.compose.project") == labels["com.docker.compose.project"]
            )
        ):
            relevant.append((event["timeNano"], kind, action, actor_id, attrs.get("exitCode")))
        if kind == "network" and actor_id == network_id:
            relevant.append((event["timeNano"], kind, action, actor_id, attrs.get("container")))

    start = [e for e in relevant if e[1:4] == ("container", "start", probe["Id"])]
    die = [e for e in relevant if e[1:4] == ("container", "die", probe["Id"])]
    if len(start) != 1 or len(die) != 1 or start[0][0] >= die[0][0]:
        raise ValueError("Missing or repeated probe start/exit events in Docker history")
    if str(die[0][4]) != str(state["ExitCode"]):
        raise ValueError("Probe Docker exit event differs from its inspected exit code")
    attachments = [e for e in relevant if e[1] == "network" and e[4] == probe["Id"]]
    connections = [e for e in attachments if e[2] == "connect"]
    if (
        len(connections) != 1
        or connections[0][0] >= start[0][0]
        or sum(e[2] == "disconnect" for e in attachments) > 1
    ):
        raise ValueError("Missing or repeated probe attachment to the verified fixture network")
    for timestamp, kind, action, actor, value in relevant:
        if not start[0][0] <= timestamp <= die[0][0]:
            continue
        if kind == "container" and action in MUTATING_EVENTS:
            if actor != probe["Id"]:
                raise ValueError("Fixture container lifecycle changed during the benchmark")
            if action not in {"start", "die"}:
                raise ValueError("Probe runtime changed during the benchmark")
        # Docker can remove the probe endpoint after FinishedAt but before die.
        if kind == "network" and (
            value != probe["Id"]
            or (action == "disconnect" and timestamp < round(finished.timestamp() * 1_000_000_000))
        ):
            raise ValueError("Fixture network changed during the benchmark")
    return {
        "start_ns": start[0][0],
        "exit_ns": die[0][0],
        "events": relevant,
        "events_sha256": configuration_sha256(relevant),
    }


def inspect_probe(workspace: Path, name: str, project: str, run_id: str, revision: str) -> dict:
    item = json.loads(check_output(["docker", "inspect", name], workspace))[0]
    labels = item["Config"]["Labels"]
    if (
        item["Name"] != f"/{name}"
        or not re.fullmatch(r"[a-f0-9]{64}", item["Id"])
        or labels.get(RUN_LABEL) != run_id
        or labels.get(SOURCE_LABEL) != revision
        or labels.get("com.docker.compose.project") != project
        or labels.get("com.docker.compose.service") != "backend-test"
        or labels.get("com.docker.compose.oneoff", "").lower() != "true"
    ):
        raise ValueError("Docker did not attest the owned one-shot probe")
    return item


def prove_probe(
    workspace: Path,
    item: dict,
    fixture: dict,
    source: Path,
    env: dict[str, str],
    command: str,
    exit_code: int,
) -> dict:
    config = item["Config"]
    host = item["HostConfig"]
    state = item["State"]
    base_env = container_environment(item)
    override = {key: base_env.pop(key, None) for key in env}
    live_mounts = [
        {
            "source": mount_source(mount["Source"]),
            "target": mount["Destination"],
            "read_only": not mount["RW"],
        }
        for mount in item["Mounts"]
        if mount["Type"] == "bind"
    ]
    expected = fixture["probe_service"]
    mounts = [
        *expected["mounts"],
        {"source": mount_source(str(source)), "target": "/audit", "read_only": True},
    ]
    if (
        item["Image"] != fixture["declared_image_ids"]["backend-test"]
        or config["Labels"].get(REVISION_LABEL) != config["Labels"][SOURCE_LABEL]
        or config["Cmd"] != ["python", command]
        or config.get("Entrypoint") != expected.get("entrypoint")
        or config.get("WorkingDir", "") != expected.get("working_dir", "")
        or override != env
        or configuration_sha256(base_env) != expected["environment_sha256"]
        or len(live_mounts) != len(item["Mounts"])
        or sorted(live_mounts, key=lambda mount: mount["target"])
        != sorted(mounts, key=lambda mount: mount["target"])
        or host["NetworkMode"] != fixture["network_identity"]["name"]
        or any(host.get(key) for key in ("PortBindings", "PublishAllPorts", "Privileged"))
        or any(host.get(key) for key in DOCKER_DNS_OVERRIDES)
    ):
        raise ValueError("Live probe image or execution configuration does not match the preflight")
    if (
        state["Status"] != "exited"
        or state["ExitCode"] != exit_code
        or state["OOMKilled"]
        or item["RestartCount"]
    ):
        raise ValueError("Probe container state does not attest exactly one matching process exit")
    lifecycle = audit_events(workspace, item, fixture)
    return {
        "id": item["Id"],
        "image_id": item["Image"],
        "started_at": state["StartedAt"],
        "finished_at": state["FinishedAt"],
        "exit_code": state["ExitCode"],
        "configuration_sha256": configuration_sha256([config, host, item["Mounts"]]),
        **lifecycle,
    }


def run(args: argparse.Namespace) -> int:
    workspace = args.workspace.resolve()
    output = args.output_dir.resolve()
    try:
        output.mkdir(parents=True, exist_ok=False)
    except FileExistsError as error:
        raise ValueError(f"Run directory already exists: {output}") from error

    run_id = uuid4().hex
    probe_name = f"orbitchat-audit-{run_id}"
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
        "attestation_required": True,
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
                for name in (
                    "run_benchmark.py",
                    "benchmark.py",
                    "ws_probe.py",
                    "summarize_benchmark.py",
                    "probe_identity.py",
                )
            },
        )
        config, containers = compose_environment(
            workspace, compose, args.project_name, benchmark=True
        )
        metadata["configuration"] = config
        revision = metadata["git_sha"]
        tested_images = {
            entry["image_id"]
            for entry in config["fixture_containers"].values()
            if entry["service"] == "api-test"
        }
        tested_images.add(config["declared_image_ids"]["backend-test"])
        api_addresses = sorted(
            address
            for entry in config["fixture_containers"].values()
            if entry["service"] == "api-test"
            for address in entry["addresses"]
        )
        if (
            not re.fullmatch(r"[a-f0-9]{40,64}", revision)
            or metadata["git_status"]
            or {config["image_revisions_by_id"][image_id] for image_id in tested_images}
            != {revision}
            or not re.fullmatch(r"[a-f0-9]{64}", config["network_identity"]["id"] or "")
            or not all(re.fullmatch(r"sha256:[a-f0-9]{64}", image_id) for image_id in tested_images)
            or not api_addresses
        ):
            raise ValueError(
                "A clean source checkout and API/probe OCI revision attestation are required"
            )
        probe_env["ORBITCHAT_AUDIT_EXPECTED_API"] = ",".join(api_addresses)
        command = [
            *compose,
            "run",
            "--name",
            probe_name,
            "--label",
            f"{RUN_LABEL}={run_id}",
            "--label",
            f"{SOURCE_LABEL}={revision}",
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
        probe_item = None
        try:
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
            probe_item = inspect_probe(workspace, probe_name, args.project_name, run_id, revision)
            probe_evidence = prove_probe(
                workspace,
                probe_item,
                config,
                source,
                probe_env,
                f"/audit/{probe}",
                metadata["benchmark_exit_code"],
            )
        finally:
            if probe_item is None:
                try:
                    probe_item = inspect_probe(
                        workspace, probe_name, args.project_name, run_id, revision
                    )
                except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
                    metadata["probe_cleanup"] = "no attestable owned container"
            if probe_item is not None:
                check_output(["docker", "rm", "-f", probe_item["Id"]], workspace)
                metadata["probe_cleanup"] = "removed by ID"
        current, current_ids = compose_environment(
            workspace, compose, args.project_name, benchmark=True
        )
        if current != config or set(current_ids) != set(containers):
            raise ValueError(
                "Fixture container identity or configuration changed during the benchmark"
            )
        if (
            check_output(["git", "rev-parse", "HEAD"], workspace).decode().strip() != revision
            or check_output(["git", "status", "--porcelain"], workspace).strip()
            or any(
                sha256((workspace / path).read_bytes()) != old
                for path, old in metadata["compose_files"].items()
            )
            or any(
                sha256((source / name).read_bytes()) != old
                for name, old in metadata["probe_sha256"].items()
            )
        ):
            raise ValueError("Source, Compose or probe files changed during the benchmark")
        metadata["attestation"] = {
            "run_id": run_id,
            "source_revision": revision,
            "probe": probe_evidence,
            "fixture": config["fixture_containers"],
            "network": config["network_identity"],
            "inputs_sha256": {
                name: sha256((output / name).read_bytes())
                for name in ("benchmark.jsonl", "docker-stats.jsonl")
            },
        }
        config["container_image_ids"]["benchmark"] = probe_evidence["image_id"]
        metadata["checkout_revision_matches_image_labels"] = True
        (output / "metadata.json").write_text(json.dumps(metadata, indent=2), encoding="utf-8")
        summary = summarize_run(output, publishing=True)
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
