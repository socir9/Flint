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
        re.fullmatch(
            r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,9})?(?:Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)",
            value,
        ),
        "timestamp",
    )
    return datetime.fromisoformat(value)


def byte_count(value: str) -> Decimal:
    match = re.fullmatch(r"(\d+(?:\.\d+)?)\s*([A-Za-z]+)", value.strip())
    if not match or match[2] not in UNITS:
        raise ValueError("Invalid byte quantity")
    quantity = Decimal(match[1]) * UNITS[match[2]]
    require(quantity <= 2**64 and (match[2] != "B" or quantity == int(quantity)), "byte quantity")
    return quantity


def limits_match(declaration: dict | None, live: dict) -> None:
    """Compare normalized Compose deploy limits to Docker HostConfig units."""
    limits = {} if declaration is None else declaration.get("limits", {})
    require(
        isinstance(limits, dict) and set(limits) <= {"memory", "cpus", "pids"}, "supported limits"
    )
    reservations = (declaration or {}).get("reservations", {})
    require(
        isinstance(reservations, dict) and set(reservations) <= {"memory", "cpus"}, "reservations"
    )
    for key, value in reservations.items():
        require(
            type(value) in (str, int, float)
            and re.fullmatch(r"[0-9]+(?:[.][0-9]+)?", str(value))
            and float(value) > 0
            and (key not in limits or float(value) <= float(limits[key])),
            "reservation range",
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


def validate_batches(
    config: dict, stats: list[dict], first: datetime, last: datetime, interval: float
) -> int:
    fixtures = config["fixture_containers"]
    required = set(fixtures)
    batch = set()
    previous = None
    count = 0
    written_time = None
    in_window = False
    capacities = {}
    for row in stats:
        instant = timestamp(row["observed_utc"])
        if instant != previous:
            if previous is not None:
                require(
                    instant > previous
                    and (instant - previous).total_seconds() + 0.000001 >= interval
                    and batch == required,
                    "ordered complete Docker sample",
                )
            previous = instant
            count += 1
            written_time = row["observed_utc"]
            batch.clear()
        require(row["observed_utc"] == written_time, "nonuniform Docker sampling timestamp")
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
                percentage = float(row[key][:-1])
                number(percentage, key)
                require(percentage <= (100 if key == "MemPerc" else 8192 * 100), key)
        resources = config["declared_resource_limits"][item["service"]] or {}
        pids = resources.get("limits", {}).get("pids")
        if pids is not None:
            require(type(pids) is int and int(row["PIDs"]) <= pids, "PID limit")
        if "PIDs" in row:
            require(re.fullmatch("[0-9]+", row["PIDs"]), "PIDs")
        used, capacity = map(byte_count, row["MemUsage"].split("/"))
        require(0 <= used <= capacity and capacity > 0, "memory usage")
        require(capacities.setdefault(name, capacity) == capacity, "changing memory capacity")
        if "MemPerc" in row:
            require(
                abs(float(row["MemPerc"][:-1]) - float(used * 100 / capacity)) <= 0.11,
                "memory percentage",
            )
        limit = config["live_resource_limits"][name]["Memory"]
        if limit:
            # Docker stats renders quantities to four significant figures.
            require(abs(capacity - limit) <= Decimal(limit) * Decimal("0.0005"), "memory capacity")
        for key in ("BlockIO", "NetIO"):
            left, right = row[key].split("/")
            byte_count(left)
            byte_count(right)
    require(batch == required and in_window, "complete Docker sample inside the measurement window")
    return count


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

    previous = timestamp(first["utc"])

    def take(name: str) -> dict:
        nonlocal previous
        row = next(rows, None)
        require(isinstance(row, dict) and row.get("kind") == name, name)
        current = timestamp(row["utc"])
        window = (current - previous).total_seconds()
        if name == "ws_live":
            require(window > 0 and max(row["ms"]) <= window * 1000 + 0.001, "WS window")
        if name == "http":
            elapsed = row["elapsed_s"]
            number(elapsed, "elapsed")
            require(elapsed > 0 and elapsed <= window + 0.000001, "HTTP window")
        if name == "ws_replay":
            require(row["connect_to_replay_complete_ms"] <= window * 1000 + 0.001, "replay window")
        previous = current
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
                    duration_ms = row["elapsed_s"] * 1000
                    require(
                        max(row["ms"]) <= duration_ms + 0.001
                        and sum(row["ms"]) <= duration_ms * concurrency + 0.001,
                        "impossible elapsed time",
                    )
                    require(row["pg_activity"], "empty PG activity")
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
