"""Summarize one explicitly selected OrbitChat benchmark run."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from collections import defaultdict
from datetime import datetime
from decimal import Decimal
from math import ceil
from pathlib import Path
from statistics import median

MEMORY_UNITS = {
    f"{prefix}B": 1024**index for index, prefix in enumerate(("", "Ki", "Mi", "Gi", "Ti", "Pi"))
}
MEMORY_UNITS.update(
    {f"{prefix}B": 1000**index for index, prefix in enumerate(("k", "M", "G", "T", "P"), 1)}
)


def used_memory_bytes(usage: str) -> int:
    used, separator, _ = usage.partition("/")
    match = re.fullmatch(r"\s*(\d+(?:\.\d+)?)\s*([A-Za-z]+)\s*", used)
    if not separator or match is None or match[2] not in MEMORY_UNITS:
        raise ValueError(f"Invalid Docker MemUsage: {usage!r}")
    return int(Decimal(match[1]) * MEMORY_UNITS[match[2]])


def read_jsonl(path: Path) -> list[dict]:
    with path.open(encoding="utf-8-sig") as file:
        return [json.loads(line) for line in file if line.strip()]


def timestamp(value: str) -> datetime:
    parsed = datetime.fromisoformat(value)
    if parsed.utcoffset() is None:
        raise ValueError(f"Timestamp has no timezone: {value!r}")
    return parsed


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


def summarize_run(run_dir: Path) -> dict:
    metadata = json.loads((run_dir / "metadata.json").read_text(encoding="utf-8"))
    if metadata.get("attestation_required"):
        attestation = metadata.get("attestation") or {}
        probe = attestation.get("probe") or {}
        if (
            attestation.get("run_id") != metadata["run_id"]
            or attestation.get("source_revision") != metadata.get("git_sha")
            or probe.get("exit_code") != 0
            or not probe.get("id")
            or not attestation.get("fixture")
        ):
            raise ValueError("This benchmark run has no verified container attestation")
        inputs = attestation.get("inputs_sha256") or {}
        if set(inputs) != {"benchmark.jsonl", "docker-stats.jsonl"} or any(
            hashlib.sha256((run_dir / name).read_bytes()).hexdigest() != expected
            for name, expected in inputs.items()
        ):
            raise ValueError("Benchmark inputs do not match the attestation")
    for source in ("benchmark", "docker_stats"):
        code = metadata[f"{source}_exit_code"]
        if code != 0:
            raise ValueError(f"{source} exited with status {code}")
    return summarize_records(
        metadata["run_id"],
        read_jsonl(run_dir / "benchmark.jsonl"),
        read_jsonl(run_dir / "docker-stats.jsonl"),
        metadata,
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--run-dir", type=Path)
    source.add_argument("--historical-benchmark", type=Path)
    parser.add_argument("--historical-stats", type=Path)
    args = parser.parse_args()
    if bool(args.historical_benchmark) != bool(args.historical_stats):
        parser.error("Historical mode requires both --historical-benchmark and --historical-stats")
    try:
        if args.run_dir is not None:
            summary = summarize_run(args.run_dir)
        else:
            summary = summarize_records(
                None,
                read_jsonl(args.historical_benchmark),
                read_jsonl(args.historical_stats),
            )
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(2, f"{error}\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
