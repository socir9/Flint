"""Generate a timing summary and PR-ready Test Evidence from process receipts.

start records the task boundary. report retains every FAIL and does not rerun
anything. Overlapping command durations are unioned, never counted twice.
Time outside measured commands is unmeasured work, not evidence of inactivity.
"""
import argparse
from datetime import datetime, timezone, timedelta
import json
import math
from pathlib import Path


def stamp(value):
    parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if parsed.tzinfo is None:
        raise ValueError("receipt timestamps must include a timezone")
    return parsed.astimezone(timezone.utc)


def read_receipt(path):
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    if "command" not in data:
        return None
    code = data.get("exit_code", data.get("exitCode"))
    if not isinstance(code, int) or isinstance(code, bool):
        raise ValueError(f"{path.name}: no process exit status")
    result = "PASS" if code == 0 else "FAIL"
    if data.get("result") != result:
        raise ValueError(f"{path.name}: outcome disagrees with process exit status")
    start = stamp(data.get("started_at", data.get("started")))
    if "duration_seconds" in data:
        seconds = float(data["duration_seconds"])
        if not math.isfinite(seconds) or seconds < 0:
            raise ValueError(f"{path.name}: invalid duration")
        end = start + timedelta(seconds=seconds)
    else:
        end = stamp(data["finished"])
    if end < start:
        raise ValueError(f"{path.name}: negative elapsed time")
    platform = {"win32": "Windows", "Windows": "Windows", "linux": "Linux", "Linux": "Linux"}.get(data.get("platform"), "Other")
    command = data["command"]
    if not isinstance(command, str):
        command = json.dumps(command, ensure_ascii=False)
    test = {"platform": platform, "kind": "automated", "area": "client", "command": command,
            "environment": "Local process receipt; CI authority is separate", "result": result,
            "source": "self-reported", "artifact": str(path)}
    if result == "FAIL":
        test["reason"] = data.get("reason") or f"Process exited {code}; retained, including failures preceding fixes."
    return {"name": path.stem, "start": start, "end": end, "seconds": (end-start).total_seconds(), "test": test}


def summarize(rows, start=None, end=None):
    if not rows:
        raise ValueError("No process receipts found")
    basis = "explicit task boundaries" if start is not None and end is not None else "first/last recorded commands, not the whole task"
    first = min(row["start"] for row in rows)
    last = max(row["end"] for row in rows)
    start, end = start or first, end or last
    if start > first or end < last or end < start:
        raise ValueError("Task boundaries do not contain all measured commands")
    merged = []
    for row in sorted(rows, key=lambda row: row["start"]):
        if merged and row["start"] <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], row["end"])
        else:
            merged.append([row["start"], row["end"]])
    covered = sum((b-a).total_seconds() for a,b in merged)
    wall = (end-start).total_seconds()
    return {"started": start.isoformat(), "finished": end.isoformat(), "boundary_basis": basis, "wall_seconds": round(wall,6),
            "command_seconds_sum": round(sum(row["seconds"] for row in rows),6),
            "measured_wall_seconds": round(covered,6), "unmeasured_wall_seconds": round(wall-covered,6),
            "note": "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
            "slowest": [{"name": row["name"], "seconds": row["seconds"], "result": row["test"]["result"]}
                        for row in sorted(rows, key=lambda row: row["seconds"], reverse=True)]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["start", "report"])
    parser.add_argument("evidence_dir", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--started-at", help="Explicit historic UTC/offset timestamp for a retrospective")
    parser.add_argument("--finished-at", help="Explicit historic UTC/offset timestamp for a retrospective")
    args = parser.parse_args()
    args.evidence_dir.mkdir(parents=True, exist_ok=True)
    marker = args.evidence_dir / "task-start.json"
    if args.action == "start":
        with marker.open("x", encoding="utf-8") as stream:
            json.dump({"started": datetime.now(timezone.utc).isoformat()}, stream)
        print(f"Recorded task start: {marker}")
        return 0
    if args.output is None:
        parser.error("report requires --output")
    rows = []
    for path in sorted(args.evidence_dir.glob("*.json")):
        row = read_receipt(path)
        if row:
            rows.append(row)
    start = stamp(args.started_at) if args.started_at else (
        stamp(json.loads(marker.read_text())["started"]) if marker.exists() else None)
    end = stamp(args.finished_at) if args.finished_at else (datetime.now(timezone.utc) if start else None)
    summary = summarize(rows, start, end)
    tests = [row["test"] for row in rows]
    for platform in ["Windows", "Linux"]:
        if not any(test["platform"] == platform for test in tests):
            tests.append({"platform": platform, "kind": "automated", "area": "client", "command": "Platform checks",
                          "environment": "No supplied process receipt", "result": "NOT RUN", "source": "self-reported",
                          "artifact": "none", "reason": "No execution receipt for this platform in the selected evidence directory."})
    evidence = {"version": 1, "tests": tests, "limitations": [summary["note"],
                "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication."]}
    text = ("# Recorded task timings\n\n"
            f"Window ({summary['boundary_basis']}): {summary['wall_seconds']:.3f}s; measured command coverage: {summary['measured_wall_seconds']:.3f}s; "
            f"outside measurements: {summary['unmeasured_wall_seconds']:.3f}s.\n\n{summary['note']}\n\n"
            "| Step | Seconds | Outcome |\n| --- | ---: | --- |\n")
    text += "".join(f"| {row['name']} | {row['seconds']:.3f} | {row['result']} |\n" for row in summary['slowest'])
    text += "\n## Test Evidence\n\n```json\n" + json.dumps(evidence,indent=2,ensure_ascii=False) + "\n```\n"
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(text,encoding="utf-8")
    args.output.with_suffix(".json").write_text(json.dumps(summary,indent=2)+"\n",encoding="utf-8")
    print(json.dumps(summary),flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
