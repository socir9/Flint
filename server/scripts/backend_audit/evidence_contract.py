"""Shared validation of Docker limits, sample batches and complete probe stages."""

from __future__ import annotations

import re
from datetime import datetime
from decimal import Decimal
from math import ceil, isclose, isfinite
from statistics import median

PLANS = (
    "history-first",
    "history-deep-disjunction",
    "history-deep-tuple-hypothesis",
    "search-selective",
    "outbox-discovery",
)
UNITS = {
    f"{prefix}B": 1024**index for index, prefix in enumerate(("", "Ki", "Mi", "Gi", "Ti", "Pi"))
}
UNITS.update(
    {f"{prefix}B": 1000**index for index, prefix in enumerate(("k", "M", "G", "T", "P"), 1)}
)


def require(condition: object, field: str) -> None:
    if not condition:
        raise ValueError(f"Invalid or missing benchmark evidence: {field}")


def number(value: object, field: str) -> None:
    require(type(value) in (float, int) and isfinite(value) and value >= 0, field)


def exact(row: dict, **expected: object) -> None:
    for key, value in expected.items():
        require(type(row[key]) is type(value) and row[key] == value, key)


def timestamp(value: str) -> datetime:
    require(
        re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,9})?(?:Z|[+-]\d\d:\d\d)", value),
        "timestamp",
    )
    return datetime.fromisoformat(value)


def byte_count(value: str) -> Decimal:
    match = re.fullmatch(r"(\d+(?:\.\d+)?)\s*([A-Za-z]+)", value.strip())
    if not match or match[2] not in UNITS:
        raise ValueError("Invalid byte quantity")
    return Decimal(match[1]) * UNITS[match[2]]


def limits_match(declaration: dict | None, live: dict) -> None:
    """Compare normalized Compose deploy limits to Docker HostConfig units."""
    limits = {} if declaration is None else declaration.get("limits", {})
    require(
        isinstance(limits, dict) and set(limits) <= {"memory", "cpus", "pids"}, "supported limits"
    )
    memory = limits.get("memory", 0)
    require(
        type(memory) in (str, int) and str(memory).isascii() and str(memory).isdigit(),
        "memory bytes",
    )
    cpu = limits.get("cpus", 0)
    require(
        type(cpu) in (int, float, str) and re.fullmatch(r"\d+(?:\.\d{1,9})?", str(cpu)), "CPU cores"
    )
    cores = Decimal(str(cpu))
    require(
        ("memory" not in limits or int(memory) > 0) and ("cpus" not in limits or cores > 0),
        "positive limits",
    )
    require(
        set(live) == {"Memory", "NanoCpus", "CpuQuota", "CpuPeriod"}
        and all(type(v) is int and v >= 0 for v in live.values()),
        "runtime limits",
    )
    exact(live, Memory=int(memory))
    quota, period = live["CpuQuota"], live["CpuPeriod"]
    if quota or period:
        require(
            quota > 0 and period > 0 and live["NanoCpus"] == 0 and cores * period == quota,
            "CPU quota/period",
        )
    else:
        require(cores * 1_000_000_000 == live["NanoCpus"], "CPU nanocores")


def validate_batches(config: dict, stats: list[dict], first: datetime, last: datetime) -> None:
    fixtures = config["fixture_containers"]
    required = set(fixtures)
    batch = set()
    previous = None
    in_window = False
    for row in stats:
        instant = timestamp(row["observed_utc"])
        if instant != previous:
            if previous is not None:
                require(instant > previous and batch == required, "ordered complete Docker sample")
            previous = instant
            batch.clear()
        name = "/" + row["Name"]
        require(name in required and name not in batch, "unique sample container")
        batch.add(name)
        item = fixtures[name]
        exact(row, Container=item["id"], ID=item["id"][:12])
        require(instant >= timestamp(item["started_at"]), "sample before container start")
        in_window |= first <= instant <= last
        for key in ("CPUPerc", "MemPerc"):
            if key in row or key == "CPUPerc":
                require(re.fullmatch(r"\d+(?:\.\d+)?%", row[key]), key)
                number(float(row[key][:-1]), key)
        if "PIDs" in row:
            require(re.fullmatch("[0-9]+", row["PIDs"]), "PIDs")
        used, capacity = map(byte_count, row["MemUsage"].split("/"))
        require(0 <= used <= capacity and capacity > 0, "memory usage")
        limit = config["live_resource_limits"][name]["Memory"]
        if limit:
            # Docker stats renders quantities to four significant figures.
            require(abs(capacity - limit) <= Decimal(limit) * Decimal("0.0005"), "memory capacity")
        for key in ("BlockIO", "NetIO"):
            left, right = row[key].split("/")
            byte_count(left)
            byte_count(right)
    require(batch == required and in_window, "complete Docker sample inside the measurement window")


def latencies(row: dict, count: int, ws: bool = False) -> None:
    samples = row["ms"]
    require(isinstance(samples, list) and len(samples) == count, "latency sample count")
    for value in samples:
        number(value, "latency")
    p95 = sorted(samples)[ceil(0.95 * count) - 1]
    expected = {"median_ms": median(samples), "p95_nearest_rank_ms" if ws else "p95_ms": p95}
    if ws:
        expected["max_ms"] = max(samples)
        exact(row, samples=count)
    for key, value in expected.items():
        number(row[key], key)
        require(row[key] == value, key)


def validate_stages(kind: str, params: dict, records: list[dict]) -> None:
    first, last = records[0], records[-1]
    ops, repeats = params["operations"], params["repeats"]
    exact(first, kind="fixture", repeats=repeats)
    exact(last, kind="complete")
    rows = iter(records[1:-1])

    def take(name: str) -> dict:
        row = next(rows, None)
        require(isinstance(row, dict) and row.get("kind") == name, name)
        return row

    if kind == "ws":
        n = params["subscribers"]
        exact(
            first,
            subscribers=n,
            channel_members=n + 1,
            writes_per_trial=ops,
            write_concurrency=1,
            replay_writes=10,
        )
        for trial in range(1, repeats + 1):
            row = take("ws_live")
            exact(row, trial=trial, subscribers=n)
            latencies(row, ops * n, ws=True)
        replay = take("ws_replay")
        exact(replay, events=10)
        number(replay["connect_to_replay_complete_ms"], "replay latency")
        exact(last, live_writes=ops * repeats, replay_events=10)
    else:
        seed = params["seed_rows"]
        exact(
            first,
            requests=ops,
            seeded_rows=seed,
            channel_members=2,
            limit=50,
            warmup=8,
            deep_cursor_offset=seed * 5 // 6,
            explain_repeats=3,
        )
        require(
            first["concurrency"] == [1, 8] and all(type(x) is int for x in first["concurrency"]),
            "concurrency",
        )
        for method, status in (("GET", "200"), ("POST", "201")):
            for concurrency in (1, 8):
                for trial in range(1, repeats + 1):
                    row = take("http")
                    exact(row, method=method, trial=trial, concurrency=concurrency)
                    latencies(row, ops)
                    require(
                        row["counts"] == {status: ops} and type(row["counts"][status]) is int,
                        "HTTP statuses",
                    )
                    number(row["elapsed_s"], "HTTP duration")
                    number(row["req_s"], "throughput")
                    require(
                        row["elapsed_s"] > 0 and isclose(row["elapsed_s"] * row["req_s"], ops),
                        "HTTP rate",
                    )
                    require(isinstance(row["pg_activity"], list), "PG samples")
                    for activity in row["pg_activity"]:
                        for key in ("connections", "active", "lock_waiters", "idle_in_transaction"):
                            require(
                                type(activity[key]) is int
                                and 0 <= activity[key] <= activity["connections"],
                                "PG activity",
                            )
                    if method == "POST":
                        outbox = take("outbox")
                        exact(
                            outbox,
                            trial=trial,
                            concurrency=concurrency,
                            rows=2 * ops,
                            published=2 * ops,
                            pending=0,
                        )
                        latencies(outbox, 2 * ops)
        for name in PLANS:
            for trial in range(1, 4):
                row = take("explain")
                exact(row, name=name, trial=trial)
                plan = row["plan"]
                number(plan["Execution Time"], "SQL time")
                hits = plan["Plan"]["Shared Hit Blocks"]
                require(type(hits) is int and hits >= 0, "SQL buffer hits")
        exact(last, total_messages=seed + 2 * ops * repeats)
    require(next(rows, None) is None, "trailing stage")
