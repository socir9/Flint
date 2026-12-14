"""Run local headless checks with bounded build storage and process evidence.

Reuses an explicit Cargo target directory; never cleans caches or fixtures.
Debug symbols and incremental copies are disabled before the first Cargo call.
"""
import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import errno
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]


def cpu_snapshot():
    """Container-level counters, not per-process attribution; absent on Windows."""
    try:
        root = Path("/sys/fs/cgroup")
        values = dict(line.split() for line in (root / "cpu.stat").read_text().splitlines())
        return {"limit": (root / "cpu.max").read_text().strip(),
                **{key: int(values[key]) for key in ("usage_usec", "nr_periods", "nr_throttled", "throttled_usec")}}
    except (OSError, ValueError, KeyError):
        return None


def cargo_command(command, release=False, release_test_reason=None, cargo_timings=False):
    """Keep Cargo options before the test-argument separator."""
    command = list(command)
    if Path(command[0]).name.lower() not in {"cargo", "cargo.exe"}:
        if release:
            raise ValueError("--release requires a Cargo command")
        return command, False
    split = command.index("--") if "--" in command else len(command)
    options, trailing = command[:split], command[split:]
    operation = 2 if len(options) > 1 and options[1].startswith("+") else 1
    operation = options[operation] if len(options) > operation else ""
    profile = None
    for index, value in enumerate(options):
        if value in {"--target-dir", "--target-dir="} or value.startswith("--target-dir="):
            raise ValueError("Set --target-dir on the wrapper so locking and timings use the same cache")
        if value == "--profile" and index + 1 < len(options):
            profile = options[index + 1]
        elif value.startswith("--profile="):
            profile = value.split("=", 1)[1]
    optimized = release or any(x in options for x in ("--release", "-r")) or profile not in {None, "dev", "test"}
    if operation == "test" and optimized and not release_test_reason:
        raise ValueError("Tests use the normal profile. For an optimization-specific regression, provide --release-test-reason")
    if release and not any(x in options for x in ("--release", "-r")):
        options.append("--release")
    timed = operation in {"build", "check", "test", "rustc"}
    if timed and cargo_timings and not any(x.startswith("--timings") for x in options):
        options.append("--timings")
    return options + trailing, timed


def default_target():
    """Reuse the main checkout's existing cache even from a feature worktree."""
    if os.environ.get("CARGO_TARGET_DIR"):
        return Path(os.environ["CARGO_TARGET_DIR"])
    common = subprocess.run(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
                            cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
    return Path(common).parent / "screenshare" / "target"


@contextmanager
def cache_lock(target, heartbeat):
    """One runner owns this target through compilation and execution, not just rustc."""
    target.mkdir(parents=True, exist_ok=True)
    with (target / ".flint-headless.lock").open("a+b") as lock:
        lock.seek(0, 2)
        if lock.tell() == 0:
            lock.write(b"0")
            lock.flush()
        started = time.monotonic()
        next_update = started + heartbeat
        while True:
            try:
                lock.seek(0)
                if os.name == "nt":
                    import msvcrt
                    msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                else:
                    import fcntl
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except OSError as error:
                if error.errno not in {errno.EACCES, errno.EAGAIN, errno.EDEADLK}:
                    raise
                if time.monotonic() >= next_update:
                    print("Waiting for the existing Cargo-cache owner", flush=True)
                    next_update = time.monotonic() + heartbeat
                time.sleep(0.1)
        try:
            yield time.monotonic() - started
        finally:
            lock.seek(0)
            if os.name == "nt":
                msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)
            else:
                fcntl.flock(lock, fcntl.LOCK_UN)


def run_recorded(command, env, output, heartbeat):
    started = time.monotonic()
    utc_start = datetime.now(timezone.utc).isoformat()
    reason = None
    cpu_before = cpu_snapshot()
    try:
        child = subprocess.Popen(command, cwd=ROOT, env=env, stdout=sys.stdout, stderr=sys.stderr,
                                 creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
        while True:
            try:
                code = child.wait(timeout=heartbeat)
                break
            except subprocess.TimeoutExpired:
                print(f"{output.stem}: still running, {time.monotonic() - started:.0f}s elapsed", flush=True)
    except OSError as error:
        code, reason = 127, str(error)
    elapsed = time.monotonic() - started
    # Local-only provenance, even under a CI environment. Hosted CI keeps using
    # the repository's separate machine-evidence wrapper around this process.
    def redact(text):
        for key, value in env.items():
            if re.search(r"secret|password|token|cookie|credential", key, re.I) and len(value) >= 6:
                text = text.replace(value, "[redacted]")
        text = re.sub(r"Bearer\s+[^\s\"']+", "Bearer [redacted]", text, flags=re.I)
        return re.sub(r"eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+", "[redacted-jwt]", text)
    record = {"version": 2, "source": "local-process", "platform": sys.platform,
              "architecture": platform.machine(), "command": redact(json.dumps(command)),
              "started": utc_start, "finished": datetime.now(timezone.utc).isoformat(),
              "duration_seconds": round(elapsed, 6), "exitCode": code,
              "result": "PASS" if code == 0 else "FAIL"}
    if reason:
        record["reason"] = redact(reason)
    cpu_after = cpu_snapshot()
    if cpu_before and cpu_after and cpu_before["limit"] == cpu_after["limit"]:
        record["container_cpu"] = {"limit": cpu_after["limit"], "scope": "whole cgroup, may include other processes",
                                   **{key + "_delta": cpu_after[key] - cpu_before[key]
                                      for key in ("usage_usec", "nr_periods", "nr_throttled", "throttled_usec")}}
    output.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    return code, elapsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, help="Existing cache; defaults to CARGO_TARGET_DIR or main checkout/screenshare/target")
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--release-test-reason", help="Explicit reason an optimized test binary is required")
    parser.add_argument("--cargo-timings", action="store_true", help="Opt in to Cargo HTML only when diagnosing compiler time")
    parser.add_argument("--dry-run", action="store_true", help="Print command/cache plan without builds, locks or output files")
    parser.add_argument("--heartbeat", type=float, default=30)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--snapshots", type=Path)
    parser.add_argument("name")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command
    if command[:1] == ["--"]:
        command = command[1:]
    if not command or args.jobs < 1 or args.heartbeat <= 0:
        parser.error("a command and positive job count are required")
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]{0,79}", args.name):
        parser.error("name must be a bounded file-safe step name")
    try:
        command, timed = cargo_command(command, args.release, args.release_test_reason, args.cargo_timings)
    except ValueError as error:
        parser.error(str(error))
    target = (args.target_dir or default_target()).resolve()
    env = os.environ.copy()
    env.update({
        "DISABLE_TELEMETRY": "1",
        "CARGO_TARGET_DIR": str(target),
        "CARGO_BUILD_JOBS": str(args.jobs),
        "CARGO_INCREMENTAL": "0",
        "CARGO_PROFILE_DEV_DEBUG": "0",
        "CARGO_PROFILE_TEST_DEBUG": "0",
        "SDL_AUDIODRIVER": "dummy",
        "SDL_VIDEODRIVER": "dummy",
    })
    for flag in list(env):
        if (flag.startswith(("SHAREVIEW_", "FLINT_")) and flag.endswith("_NATIVE")) or flag == "FLINT_DEVICE_ACCEPTANCE":
            env.pop(flag, None)
    if args.snapshots:
        env["FLINT_PREVIEW_ARTIFACTS"] = str(args.snapshots.resolve())
    else:
        env.pop("FLINT_PREVIEW_ARTIFACTS", None)
    output = args.evidence_dir.resolve() / (args.name + ".json")
    if args.dry_run:
        print(json.dumps({"command": command, "target": str(target), "cache_exists": target.exists(),
                          "jobs": args.jobs, "cargo_timings": any(x.startswith("--timings") for x in command),
                          "receipt": str(output), "executed": False}))
        return 0
    output.parent.mkdir(parents=True, exist_ok=True)
    # Reserve the receipt before launch: failed/previous runs cannot be overwritten.
    try:
        output.open("x").close()
    except FileExistsError:
        parser.error("Evidence already exists; choose a new step name to retain prior results")
    started = datetime.now(timezone.utc).isoformat()
    report = None
    wait = 0.0
    if timed:
        with cache_lock(target, args.heartbeat) as wait:
            timing_root = target / "cargo-timings"
            collect_timings = any(x.startswith("--timings") for x in command)
            before = {p: p.stat().st_mtime_ns for p in timing_root.glob("cargo-timing-*.html")} if collect_timings else {}
            code, elapsed = run_recorded(command, env, output, args.heartbeat)
            created = [p for p in timing_root.glob("cargo-timing-*.html")
                       if not p.is_symlink() and p.stat().st_mtime_ns != before.get(p)] if collect_timings else []
            if created:
                source = max(created, key=lambda p: p.stat().st_mtime_ns)
                report = args.name + ".cargo-timing.html"
                shutil.copyfile(source, output.parent / report)
    else:
        code, elapsed = run_recorded(command, env, output, args.heartbeat)
    timing = {"schema": 1, "started": started, "finished": datetime.now(timezone.utc).isoformat(),
              "child_wall_seconds": round(elapsed, 6), "cache_wait_seconds": round(wait, 6),
              "exit_code": code, "receipt": output.name, "cargo_timing_report": report,
              "release_test_reason": args.release_test_reason}
    with output.with_suffix(".timing.json").open("x", encoding="utf-8") as stream:
        json.dump(timing, stream, indent=2)
        stream.write("\n")
    print(json.dumps(timing), flush=True)
    return code


if __name__ == "__main__":
    sys.exit(main())
