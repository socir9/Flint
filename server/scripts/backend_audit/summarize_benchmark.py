"""Summarize one explicitly selected OrbitChat benchmark run."""

from __future__ import annotations

import argparse
import hashlib
import ipaddress
import json
import re
from collections import defaultdict
from datetime import datetime
from math import ceil, isfinite
from pathlib import Path
from statistics import median

from evidence_contract import (
    byte_count,
    limits_match,
    require,
    timestamp,
    validate_batches,
    validate_stages,
)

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


def used_memory_bytes(usage: str) -> int:
    used, separator, _ = usage.partition("/")
    if not separator:
        raise ValueError("Invalid Docker MemUsage")
    return int(byte_count(used))


def reject_constant(token: str) -> None:
    raise ValueError(f"Invalid JSON number: {token}")


def unique_fields(pairs: list) -> dict:
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate evidence field")
    return result


def parse_jsonl(contents: bytes) -> list[dict]:
    return [
        json.loads(line, object_pairs_hook=unique_fields, parse_constant=reject_constant)
        for line in contents.decode("utf-8-sig").splitlines()
        if line.strip()
    ]


def read_jsonl(path: Path) -> list[dict]:
    return parse_jsonl(path.read_bytes())


def latency_summary(values: list[float]) -> dict[str, int | float]:
    ordered = sorted(values)
    return {
        "samples": len(ordered),
        "median_ms": median(ordered),
        "p95_nearest_rank_ms": ordered[ceil(0.95 * len(ordered)) - 1],
        "max_ms": ordered[-1],
    }


def summarize_records(
    run_id: str | None, benchmark: list[dict], stats: list[dict], metadata: dict | None = None
) -> dict:
    if (
        [row["kind"] for row in benchmark if row["kind"] in {"fixture", "complete"}]
        != [
            "fixture",
            "complete",
        ]
        or benchmark[0]["kind"] != "fixture"
        or benchmark[-1]["kind"] != "complete"
    ):
        raise ValueError("Benchmark requires one opening fixture and one closing complete record")
    if any(row.get("run_id") != run_id for row in (*benchmark, *stats)):
        raise ValueError("Input run_id does not match the selected run")
    benchmark_times = [timestamp(row["utc"]) for row in benchmark]
    first, last = benchmark_times[0], benchmark_times[-1]
    if first >= last or sorted(benchmark_times) != benchmark_times:
        raise ValueError("Invalid benchmark time window")
    stats_times = [timestamp(row["observed_utc"]) for row in stats]
    if metadata is not None:
        start, end = (timestamp(metadata[key]) for key in ("started_utc", "finished_utc"))
        if not (start <= first <= last <= end) or any(t < start or t > end for t in stats_times):
            raise ValueError("Input time window does not match run metadata")
    matching_stats: dict[str, list[tuple[datetime, dict]]] = defaultdict(list)
    for time, row in zip(stats_times, stats, strict=True):
        if first <= time <= last:
            matching_stats[row["Name"]].append((time, row))
    if not matching_stats:
        raise ValueError("No Docker stats samples inside the benchmark time window")

    resources = {}
    for name, samples in sorted(matching_stats.items()):
        rows = [row for _, row in sorted(samples, key=lambda pair: pair[0])]
        ram = max(rows, key=lambda row: used_memory_bytes(row["MemUsage"]))
        resources[name] = {
            "samples": len(rows),
            "peak_cpu_percent": max(float(row["CPUPerc"].rstrip("%")) for row in rows),
            "peak_ram_bytes": used_memory_bytes(ram["MemUsage"]),
            "peak_ram_display": ram["MemUsage"].split("/", 1)[0].strip(),
            "block_io_first": rows[0]["BlockIO"],
            "block_io_last": rows[-1]["BlockIO"],
            "net_io_first": rows[0]["NetIO"],
            "net_io_last": rows[-1]["NetIO"],
        }

    http: dict[tuple[str, int], list[dict]] = defaultdict(list)
    explain: dict[str, list[dict]] = defaultdict(list)
    for row in benchmark:
        if row["kind"] == "http":
            http[row["method"], row["concurrency"]].append(row)
        elif row["kind"] == "explain":
            explain[row["name"]].append(row["plan"])
    ws = [row for row in benchmark if row["kind"] == "ws_live"]
    outbox = [x for row in benchmark if row["kind"] == "outbox" for x in row["ms"]]
    if metadata is not None:
        kind = metadata["kind"]
        if (kind == "rest" and (not http or ws)) or (kind == "ws" and (not ws or http)):
            raise ValueError("Benchmark record types do not match the selected run kind")
    return {
        "run_id": run_id,
        "fixture": benchmark[0],
        "complete": benchmark[-1],
        "percentile_method": "nearest rank (ceil(0.95 * n)), pooled raw samples",
        "resources": resources,
        "http": [
            {
                "method": method,
                "concurrency": concurrency,
                "trials": len(rows),
                "median_req_s": median(row["req_s"] for row in rows),
                "peak_connections": max(
                    (sample["connections"] for row in rows for sample in row["pg_activity"]),
                    default=None,
                ),
                "peak_lock_waiters": max(
                    (sample["lock_waiters"] for row in rows for sample in row["pg_activity"]),
                    default=None,
                ),
                **latency_summary([sample for row in rows for sample in row["ms"]]),
            }
            for (method, concurrency), rows in sorted(http.items())
        ],
        "sql": [
            {
                "name": name,
                "trials": len(plans),
                "median_execution_ms": median(plan["Execution Time"] for plan in plans),
                "median_shared_hit_blocks": median(
                    plan["Plan"]["Shared Hit Blocks"] for plan in plans
                ),
            }
            for name, plans in sorted(explain.items())
        ],
        "ws_live": latency_summary([sample for row in ws for sample in row["ms"]]) if ws else None,
        "ws_replay": next((row for row in benchmark if row["kind"] == "ws_replay"), None),
        "outbox_lag": latency_summary(outbox) if outbox else None,
    }


def digest(value: str) -> bool:
    return bool(re.fullmatch(r"[a-f0-9]{64}", value)) and value != "0" * 64


def nonempty(value: object) -> bool:
    return isinstance(value, str) and bool(value.strip())


def validate_lifecycle(
    events: list, probe_id: str, network_id: str, finished: datetime
) -> tuple[int, int]:
    """The live runner and offline reader must agree on every event in the execution window."""
    expected = [
        ("container", "create", probe_id, None),
        ("network", "connect", network_id, probe_id),
        ("container", "start", probe_id, None),
        ("network", "disconnect", network_id, probe_id),
        ("container", "die", probe_id, "0"),
    ]
    require(isinstance(events, list) and len(events) == len(expected), "lifecycle anchors")
    previous = 0
    for event, signature in zip(events, expected, strict=True):
        require(
            isinstance(event, (list, tuple)) and tuple(event[1:]) == signature,
            "unexpected lifecycle event",
        )
        instant = event[0]
        require(type(instant) is int and instant > previous, "ordered lifecycle")
        previous = instant
    start, disconnected, end = (event[0] for event in events[2:])
    finish_ns = int(finished.timestamp() * 1e9)
    require(finish_ns <= disconnected and end <= finish_ns + 1_000_000_000, "Docker exit window")
    return start, end


def verify_command(meta: dict, addresses: list[str]) -> None:
    command = meta["command"]
    require(isinstance(command, list) and all(map(nonempty, command)), "command")
    project = meta["project"]
    require(re.fullmatch("[a-z0-9][a-z0-9_-]*", project), "project")
    files = meta["compose_files"]
    require(
        isinstance(files, dict)
        and files
        and all(nonempty(k) and digest(v) for k, v in files.items()),
        "compose_files",
    )
    prefix = ["docker", "compose", "-p", project]
    for name in files:
        prefix.append("-f")
        path = command[len(prefix)].replace(chr(92), "/")
        source = name.replace(chr(92), "/")
        require(path == source or path.endswith("/" + source), "Compose path")
        prefix.append(command[len(prefix)])
    run_id = meta["run_id"]
    prefix.extend(
        [
            "--profile",
            "test",
            "run",
            "--name",
            f"orbitchat-audit-{run_id}",
            "--label",
            f"io.orbitchat.audit.run={run_id}",
            "--label",
            f"io.orbitchat.audit.source={meta['git_sha']}",
            "--no-deps",
            "--pull",
            "never",
            "-T",
            "-v",
        ]
    )
    mount = command[len(prefix)]
    require(mount.endswith(":/audit:ro") and len(mount) > 10, "audit mount")
    prefix.extend([mount, "-e", "DISABLE_TELEMETRY=1", "-e", f"ORBITCHAT_AUDIT_RUN_ID={run_id}"])
    params = meta["parameters"]
    keys = ("operations", "repeats", "seed_rows", "subscribers", "stats_interval_seconds")
    require(isinstance(params, dict) and set(params) == set(keys), "parameters")
    for key in keys:
        value = params[key]
        require(
            type(value) is int
            or (key == "stats_interval_seconds" and type(value) is float and isfinite(value)),
            key,
        )
        require(value > 0, key)
        prefix.extend(["-e", f"ORBITCHAT_AUDIT_{key.upper()}={value}"])
    require(params["seed_rows"] >= 6 and params["subscribers"] <= 8, "fixture size")
    script = {"rest": "benchmark.py", "ws": "ws_probe.py"}[meta["kind"]]
    prefix.extend(
        [
            "-e",
            "ORBITCHAT_AUDIT_EXPECTED_API=" + ",".join(addresses),
            "backend-test",
            "python",
            "/audit/" + script,
        ]
    )
    require(command == prefix, "execution command")


def verify_configuration(meta: dict, proof: dict) -> list[str]:
    config = meta["configuration"]
    network = proof["network"]
    require(
        network == config["network_identity"]
        and digest(network["id"])
        and nonempty(network["name"])
        and config["isolated_test_network"] is True,
        "network identity",
    )
    fixture = proof["fixture"]
    require(
        isinstance(fixture, dict)
        and json.dumps(fixture, sort_keys=True)
        == json.dumps(config["fixture_containers"], sort_keys=True),
        "fixture identity",
    )
    live = config["live_resource_limits"]
    require(set(live) == set(fixture), "live limits")
    declared = config["declared_image_ids"]
    require(isinstance(declared, dict) and isinstance(live, dict), "image and resource maps")
    services = {"postgres-test", "redis-test", "minio-test", "livekit-test", "api-test"}
    require(set(declared) == services | {"backend-test"}, "image services")
    names = config["configured_images"]
    limits = config["declared_resource_limits"]
    require(set(names) == set(limits) and set(names) >= set(declared), "configured services")
    revisions = config["image_revisions_by_id"]
    repositories = config["image_repo_digests_by_id"]
    require(set(revisions) == set(repositories) == set(declared.values()), "image inventory")
    require(set(names) <= set(declared) | {"migrate-test", "minio-init-test"}, "unknown service")
    assigned = {}
    for service, identifier in declared.items():
        require(identifier.startswith("sha256:") and digest(identifier[7:]), "image ID")
        refs = repositories[identifier]
        require(
            isinstance(refs, list)
            and refs
            and all(re.fullmatch(r"[^@\s]+@sha256:[a-f0-9]{64}", ref) for ref in refs),
            "repository digests",
        )
        name = names[service]
        if name is None:
            name = f"{meta['project']}-{service}"
        require(nonempty(name), "configured image")
        for reference in (name, *refs):
            require(
                assigned.setdefault(reference, identifier) == identifier,
                "conflicting image references",
            )
        repository = name.split("@")[0]
        if ":" in repository.split("/")[-1]:
            repository = repository.rsplit(":", 1)[0]
        require(
            any(ref == name if "@" in name else ref.startswith(repository + "@") for ref in refs),
            "image repository",
        )
        if service in {"api-test", "backend-test"}:
            require(revisions[identifier] == meta["git_sha"], "OCI revision")
        elif revisions[identifier] is not None:
            require(nonempty(revisions[identifier]), "dependency revision")
        if limits[service] is not None:
            require(
                isinstance(limits[service], dict)
                and limits[service]
                and set(limits[service]) <= {"limits", "reservations"},
                "service resources",
            )
            for resource in limits[service].values():
                require(isinstance(resource, dict) and resource, "resource definition")
                for value in resource.values():
                    require(
                        type(value) in (str, int, float)
                        and isfinite(float(value))
                        and float(value) > 0,
                        "resource limit",
                    )
    require(all(nonempty(v) or v is None for v in names.values()), "service image names")
    probe = proof["probe"]
    require(declared["backend-test"] == probe["image_id"], "probe image")
    images = {"benchmark": probe["image_id"]}
    ids = {probe["id"]}
    hosts = set()
    addresses = []
    found = []
    for name, item in fixture.items():
        service = item["service"]
        found.append(service)
        require(name.startswith("/") and len(name) > 1 and service in services, "fixture service")
        require(digest(item["id"]) and item["id"] not in ids, "container ID")
        ids.add(item["id"])
        require(
            declared[service] == item["image_id"] and digest(item["configuration_sha256"]),
            "fixture image/config",
        )
        require(type(item["restart_count"]) is int and item["restart_count"] >= 0, "restart count")
        require(timestamp(item["started_at"]) <= timestamp(meta["started_utc"]), "fixture startup")
        require(isinstance(item["addresses"], list) and item["addresses"], "fixture addresses")
        for address in item["addresses"]:
            require(
                nonempty(address)
                and str(ipaddress.ip_address(address)) == address
                and address not in hosts,
                "container address",
            )
            hosts.add(address)
            if service == "api-test":
                addresses.append(address)
        images[name] = item["image_id"]
        limits_match(limits[service], live[name])
    require(
        set(found) == services and all(found.count(k) == 1 for k in services - {"api-test"}),
        "fixture cardinality",
    )
    require(images == config["container_image_ids"], "observed images")
    model = config["probe_service"]
    require(
        digest(model["environment_sha256"])
        and nonempty(model["working_dir"])
        and model["entrypoint"] in (None, []),
        "probe defaults",
    )
    mounts = model["mounts"]
    require(
        isinstance(mounts, list)
        and len(mounts) == 2
        and {m["target"] for m in mounts} == {"/contracts", "/artifacts"},
        "mounts",
    )
    for mount in mounts:
        require(
            nonempty(mount["source"])
            and mount["read_only"] is (mount["target"] == "/contracts")
            and mount["target"] in {"/contracts", "/artifacts"}
            and type(mount["read_only"]) is bool,
            "mount definition",
        )
    return sorted(addresses)


def verify_attestation(
    contents: dict[str, bytes], metadata: dict, benchmark: list[dict], stats: list[dict]
) -> None:
    require("error" not in metadata, "failed receipt")
    if metadata.get("attestation_required") is not True:
        raise ValueError("This benchmark run has no verified container attestation")
    proof = metadata["attestation"]
    probe = proof["probe"]
    require(
        re.fullmatch("[a-f0-9]{32}", metadata["run_id"]) and proof["run_id"] == metadata["run_id"],
        "run ID",
    )
    revision = metadata["git_sha"]
    require(
        re.fullmatch("(?:[a-f0-9]{40}|[a-f0-9]{64})", revision)
        and revision != "0" * len(revision)
        and revision == proof["source_revision"],
        "source revision",
    )
    require(
        metadata["git_status"] == []
        and metadata["git_tracked_diff_sha256"] == hashlib.sha256(b"").hexdigest(),
        "clean checkout",
    )
    require(
        metadata["checkout_revision_matches_image_labels"] is True
        and metadata["probe_cleanup"] == "removed by ID",
        "image check and cleanup",
    )
    hashes = metadata["probe_sha256"]
    extended = "evidence_contract.py" in hashes
    if extended:
        require(
            type(metadata["schema_version"]) is int and metadata["schema_version"] == 2,
            "schema version",
        )
        sealed = {k: v for k, v in metadata.items() if k not in {"status", "receipt_sha256"}}
        payload = json.dumps(
            sealed, sort_keys=True, separators=(",", ":"), allow_nan=False
        ).encode()
        require(hashlib.sha256(payload).hexdigest() == metadata["receipt_sha256"], "receipt digest")
        limits_match(
            metadata["configuration"]["declared_resource_limits"]["backend-test"],
            probe["resource_limits"],
        )
    else:
        require(
            not {"schema_version", "receipt_sha256", "batch_count"}.intersection(metadata)
            and "resource_limits" not in probe,
            "mixed receipt versions",
        )

    require(
        set(hashes)
        == {
            "run_benchmark.py",
            "benchmark.py",
            "ws_probe.py",
            "summarize_benchmark.py",
            "probe_identity.py",
            *({"evidence_contract.py"} if extended else set()),
        }
        and all(map(digest, hashes.values()))
        and len(set(hashes.values())) == len(hashes),
        "probe fingerprints",
    )
    require(metadata["metrics"] == METRICS, "metric definitions")
    require(
        digest(probe["id"])
        and digest(probe["configuration_sha256"])
        and type(probe["exit_code"]) is int
        and probe["exit_code"] == 0,
        "probe identity and exit",
    )
    addresses = verify_configuration(metadata, proof)
    verify_command(metadata, addresses)
    events = probe["events"]
    encoded = json.dumps(events, sort_keys=True, separators=(",", ":")).encode()
    require(hashlib.sha256(encoded).hexdigest() == probe["events_sha256"], "events digest")
    finished = timestamp(probe["finished_at"])
    start, end = validate_lifecycle(events, probe["id"], proof["network"]["id"], finished)
    require(
        type(probe["start_ns"]) is int
        and type(probe["exit_ns"]) is int
        and (start, end) == (probe["start_ns"], probe["exit_ns"]),
        "event anchors",
    )
    require(
        int(timestamp(probe["started_at"]).timestamp() * 1e9) - 1000 <= start
        and probe["events"][0][0]
        >= int(timestamp(probe["started_at"]).timestamp() * 1e9) - 1_000_000_000
        and start <= int(finished.timestamp() * 1e9) + 1000
        and int(finished.timestamp() * 1e9) - 1000 <= end,
        "Docker lifecycle timestamps",
    )
    require(
        timestamp(metadata["started_utc"])
        <= timestamp(probe["started_at"])
        <= timestamp(benchmark[0]["utc"])
        <= timestamp(benchmark[-1]["utc"])
        <= finished
        <= timestamp(metadata["finished_utc"]),
        "process window",
    )
    inputs = proof["inputs_sha256"]
    if set(inputs) != set(contents) or any(
        hashlib.sha256(contents[name]).hexdigest() != expected for name, expected in inputs.items()
    ):
        raise ValueError("Benchmark inputs do not match the attestation")
    require(
        benchmark[0]["api_target"] == {"host": "api-test", "addresses": addresses},
        "API destination",
    )
    first, last = timestamp(benchmark[0]["utc"]), timestamp(benchmark[-1]["utc"])
    require(
        start <= int(first.timestamp() * 1e9) + 1000 and end >= int(last.timestamp() * 1e9) - 1000,
        "event measurement window",
    )
    validate_stages(metadata["kind"], metadata["parameters"], benchmark)
    batches = validate_batches(
        metadata["configuration"],
        stats,
        first,
        last,
        metadata["parameters"]["stats_interval_seconds"],
    )
    if extended:
        require(
            type(metadata["batch_count"]) is int and metadata["batch_count"] == batches,
            "batch count",
        )


def _summarize_run(run_dir: Path, *, publishing: bool = False, legacy: bool = False) -> dict:
    metadata = json.loads(
        (run_dir / "metadata.json").read_text(encoding="utf-8"),
        object_pairs_hook=unique_fields,
        parse_constant=reject_constant,
    )
    require(isinstance(metadata, dict), "metadata")
    if not legacy and metadata.get("status") != ("FAILED" if publishing else "PASS"):
        raise ValueError("This benchmark run has no verified container attestation or PASS")
    for source in ("benchmark", "docker_stats"):
        code = metadata.get(f"{source}_exit_code")
        if type(code) is not int or code != 0:
            raise ValueError(f"{source} exited with status {code}")
    contents = {
        name: (run_dir / name).read_bytes() for name in ("benchmark.jsonl", "docker-stats.jsonl")
    }
    benchmark = parse_jsonl(contents["benchmark.jsonl"])
    stats = parse_jsonl(contents["docker-stats.jsonl"])
    if not legacy:
        try:
            verify_attestation(contents, metadata, benchmark, stats)
        except (KeyError, TypeError, IndexError, AttributeError, OverflowError) as error:
            raise ValueError("Malformed or incomplete benchmark evidence") from error
    summary = summarize_records(
        metadata["run_id"],
        benchmark,
        stats,
        metadata,
    )
    summary["attestation"] = "legacy-unverified" if legacy else "verified"
    if not legacy and not publishing:
        # The first archive format did not record the collector's batch count.
        # Compare only after independently deriving every reported value from raw data.
        archived = json.loads(
            (run_dir / "summary.json").read_bytes(),
            object_pairs_hook=unique_fields,
            parse_constant=reject_constant,
        )
        require(
            json.dumps(archived, sort_keys=True, allow_nan=False)
            == json.dumps(summary, sort_keys=True, allow_nan=False),
            "archived summary",
        )
    return summary


def summarize_run(run_dir: Path, *, publishing: bool = False, legacy: bool = False) -> dict:
    try:
        return _summarize_run(run_dir, publishing=publishing, legacy=legacy)
    except (
        KeyError,
        TypeError,
        IndexError,
        AttributeError,
        OverflowError,
        FileNotFoundError,
    ) as error:
        raise ValueError(f"Malformed or incomplete benchmark evidence: {error}") from error


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--run-dir", type=Path)
    source.add_argument("--legacy-run-dir", type=Path)
    source.add_argument("--historical-benchmark", type=Path)
    parser.add_argument("--historical-stats", type=Path)
    args = parser.parse_args()
    if bool(args.historical_benchmark) != bool(args.historical_stats):
        parser.error("Historical mode requires both --historical-benchmark and --historical-stats")
    try:
        if args.run_dir is not None:
            summary = summarize_run(args.run_dir)
        elif args.legacy_run_dir is not None:
            summary = summarize_run(args.legacy_run_dir, legacy=True)
        else:
            summary = summarize_records(
                None,
                read_jsonl(args.historical_benchmark),
                read_jsonl(args.historical_stats),
            )
            summary["attestation"] = "legacy-unverified"
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        IndexError,
        AttributeError,
        OverflowError,
    ) as error:
        parser.exit(2, f"{error}\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
