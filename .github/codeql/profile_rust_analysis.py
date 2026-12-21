#!/usr/bin/env python3
"""Summarize Rust CodeQL evaluator logs without exposing source diagnostics."""
from __future__ import annotations

import re
import sys
from collections import Counter
from pathlib import Path


ITERATION = re.compile(r"Starting to evaluate predicate ([^\s].*?)\s*\(iteration (\d+)\)")
RELATION = re.compile(r"Created relation ([^\s].*?) with ([0-9]+) rows")
DONE = re.compile(r"Evaluation done;.*?(?:in|after) ([0-9]+(?:\.[0-9]+)?)s")


def profile(log_dir: Path) -> tuple[Counter[str], list[tuple[str, int]], list[tuple[str, float]]]:
    iterations: Counter[str] = Counter()
    relations: list[tuple[str, int]] = []
    durations: list[tuple[str, float]] = []
    for path in sorted(log_dir.glob("execute-queries-*.log")):
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            match = ITERATION.search(line)
            if match:
                iterations[match.group(1)] += 1
            match = RELATION.search(line)
            if match:
                relations.append((match.group(1), int(match.group(2))))
            match = DONE.search(line)
            if match:
                durations.append((path.name, float(match.group(1))))
    return iterations, relations, durations


def main() -> int:
    root = Path(sys.argv[1]) if len(sys.argv) == 2 else Path(".")
    iterations, relations, durations = profile(root)
    print("### Rust CodeQL evaluator profile")
    print(f"- Query log files: {len(list(root.glob('execute-queries-*.log')))}")
    print(f"- TypeInference iteration records: {sum(iterations.values())}")
    if iterations:
        print("\nTop predicates by iteration records")
        for name, count in iterations.most_common(10):
            print(f"- `{name}` — {count}")
    if relations:
        print("\nLargest generated relations")
        for name, rows in sorted(relations, key=lambda item: item[1], reverse=True)[:10]:
            print(f"- `{name}` — {rows} rows")
    if durations:
        print(f"\nQuery log duration records: {len(durations)}")
        print(f"- Largest recorded log duration: {max(value for _, value in durations):.3f}s")
    if not iterations and not relations:
        print("- No evaluator predicate records were present in the available logs.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
