"""Sample only owned native benchmark PIDs. Keep raw samples and exact build.

Windows working set/private commit and Linux RSS/PSS/private resident are distinct
metrics. No host cache flush, process cleanup, hardware or system tuning is used.
"""
import argparse
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import platform
import queue
import statistics
import subprocess
import sys
import threading
import time

SCENARIOS = ["cold-start", "idle", "active-chat", "large-history", "image-preview",
             "audio-playback", "video-playback", "voice-call", "video-call"]


class WindowsProcess:
    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
            (name, ctypes.c_size_t) for name in ["PeakWorkingSetSize", "WorkingSetSize",
                "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
                "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage", "PrivateUsage"]]

    def __init__(self, pid):
        self.kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        self.psapi = ctypes.WinDLL("psapi", use_last_error=True)
        self.kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        self.kernel.OpenProcess.restype = wintypes.HANDLE
        self.kernel.CloseHandle.argtypes = [wintypes.HANDLE]
        self.kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
        self.psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(self.Counters), wintypes.DWORD]
        self.handle = self.kernel.OpenProcess(0x0400 | 0x0010, False, pid)
        if not self.handle:
            raise ctypes.WinError(ctypes.get_last_error())

    def sample(self):
        counters = self.Counters(); counters.cb = ctypes.sizeof(counters)
        times = [wintypes.FILETIME() for _ in range(4)]
        if not self.psapi.GetProcessMemoryInfo(self.handle, ctypes.byref(counters), counters.cb):
            raise ctypes.WinError(ctypes.get_last_error())
        if not self.kernel.GetProcessTimes(self.handle, *[ctypes.byref(t) for t in times]):
            raise ctypes.WinError(ctypes.get_last_error())
        return {"working_set_bytes": counters.WorkingSetSize,
                "private_commit_bytes": counters.PrivateUsage,
                "peak_working_set_bytes": counters.PeakWorkingSetSize,
                "cpu_seconds": sum((t.dwHighDateTime << 32) | t.dwLowDateTime for t in times[2:]) / 10_000_000}

    def close(self):
        self.kernel.CloseHandle(self.handle)


class LinuxProcess:
    def __init__(self, pid):
        self.root = Path("/proc") / str(pid)
        self.ticks = os.sysconf("SC_CLK_TCK")

    def sample(self):
        fields = (self.root / "stat").read_text().rpartition(")")[2].split()
        memory = {}
        for line in (self.root / "smaps_rollup").read_text().splitlines():
            if ":" in line and line.split(":", 1)[0] in {"Rss", "Pss", "Private_Clean", "Private_Dirty", "Swap"}:
                key, value = line.split(":", 1)
                memory[key] = int(value.split()[0]) * 1024
        return {"rss_bytes": memory["Rss"], "pss_bytes": memory["Pss"],
                "private_resident_bytes": memory.get("Private_Clean", 0) + memory.get("Private_Dirty", 0),
                "swap_bytes": memory.get("Swap", 0), "threads": int(fields[17]),
                "cpu_seconds": (int(fields[11]) + int(fields[12])) / self.ticks}

    def close(self):
        pass


def one(binary, owner, scenario, seconds, output):
    command = [str(binary), "--benchmark", str(owner), scenario, str(seconds)]
    started = time.perf_counter()
    options = {"creationflags": 0x08000000} if sys.platform == "win32" else {}
    with (output / f"{scenario}.stderr.log").open("w", encoding="utf-8") as stderr:
        child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=stderr, text=True,
                                 encoding="utf-8", bufsize=1, **options)
        events = queue.Queue()
        def read():
            with (output / f"{scenario}.stdout.log").open("w", encoding="utf-8") as log:
                for line in child.stdout:
                    log.write(line); log.flush()
                    if line.startswith("BENCH_"):
                        prefix, value = line.split(" ", 1)
                        events.put((prefix, json.loads(value), time.perf_counter()))
        reader = threading.Thread(target=read, daemon=True); reader.start()
        process = WindowsProcess(child.pid) if sys.platform == "win32" else LinuxProcess(child.pid)
        record = {"command": command, "pid": child.pid, "samples": [], "phase": "setup"}
        ready = None
        try:
            deadline = started + 240 + seconds
            while True:
                while not events.empty():
                    prefix, value, stamp = events.get_nowait()
                    record[prefix.removeprefix("BENCH_").lower()] = value
                    if prefix == "BENCH_FRAME": record["process_to_first_frame_ms"] = (stamp-started)*1000
                    if prefix == "BENCH_READY": ready = stamp; record["phase"] = "measurement"
                    if prefix in {"BENCH_SAMPLE_END", "BENCH_DONE"}: record["phase"] = "cleanup"
                if child.poll() is not None:
                    reader.join(timeout=2)
                    # Flush the final event before evaluating the process result.
                    while not events.empty():
                        prefix, value, stamp = events.get_nowait()
                        record[prefix.removeprefix("BENCH_").lower()] = value
                    break
                if record["phase"] == "measurement":
                    try:
                        sample = process.sample(); sample["elapsed_seconds"] = time.perf_counter()-ready
                        record["samples"].append(sample)
                    except (OSError, ProcessLookupError):
                        if child.poll() is None: raise
                if time.perf_counter() > deadline:
                    # Only this owned benchmark process; its synthetic peer gets
                    # EOF on the parent pipe and has its own bounded lifetime.
                    child.kill(); child.wait(); raise TimeoutError("Owned native benchmark timed out")
                time.sleep(0.1)
            record["exit_code"] = child.returncode
            if child.returncode != 0 or "done" not in record or len(record["samples"]) < 5:
                raise RuntimeError(f"{scenario}: incomplete native workload, exit {child.returncode}")
            samples = record["samples"]
            metrics = sorted(set(samples[0]) - {"cpu_seconds", "elapsed_seconds"})
            record["summary"] = {key: {"median": statistics.median(s[key] for s in samples),
                                        "peak": max(s[key] for s in samples)} for key in metrics}
            wall = samples[-1]["elapsed_seconds"] - samples[0]["elapsed_seconds"]
            record["summary"]["cpu_percent_one_core"] = 100*(samples[-1]["cpu_seconds"]-samples[0]["cpu_seconds"])/wall
            record["result"] = "PASS"
        finally:
            if child.poll() is None:
                child.kill(); child.wait()  # This invocation's measured fixture only.
            process.close()
            record.setdefault("result", "FAIL")
            (output / f"{scenario}.json").write_text(json.dumps(record, indent=2), encoding="utf-8")
    return record


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--owner", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--seconds", type=int, default=10)
    parser.add_argument("--repetitions", type=int, default=3)
    parser.add_argument("--scenarios", nargs="+", choices=SCENARIOS, default=SCENARIOS)
    parser.add_argument("--allow-debug", action="store_true", help="Smoke verification only; never Release performance evidence")
    args = parser.parse_args()
    if not 2 <= args.seconds <= 60 or not 1 <= args.repetitions <= 5:
        parser.error("Bounded durations/repetitions required")
    binary = args.binary.resolve(); owner = args.owner.resolve(); output = args.output.resolve()
    native = Path(__file__).resolve().parents[1]
    output.relative_to(native / "artifacts")
    output.mkdir(parents=True, exist_ok=False)
    options = {"creationflags": 0x08000000} if sys.platform == "win32" else {}
    info = json.loads(subprocess.check_output([str(binary), "--build-info"], text=True, **options))
    if not info.get("optimized") and not args.allow_debug:
        raise SystemExit("Release binary is required for performance measurements")
    report = {"source": "local-process", "kind": "debug-smoke" if not info.get("optimized") else "release-performance",
              "build_info": info, "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
              "platform": platform.platform(), "logical_cpus": os.cpu_count(), "checks": [],
              "limits": ["Software offscreen Slint at 1280x800; no OS compositor/tray/toast or physical devices.",
                         "Cold start means a new process; filesystem cache is not flushed.",
                         "Only primary client PID is measured; services, peer and Docker/VM overhead are excluded.",
                         "Windows private commit is not Linux private resident/PSS; compare named metrics only.",
                         "GPU: not used by the software renderer; hardware encoding is not claimed."]}
    try:
        report["source_head"] = os.environ.get("ORBITCHAT_SOURCE_SHA") or subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=Path(__file__).resolve().parents[1], text=True, stderr=subprocess.DEVNULL).strip()
    except (OSError, subprocess.CalledProcessError):
        report["source_head"] = None
    inputs = sorted((native / "rust").rglob("*.rs")) + sorted((native / "ui").glob("*.slint")) + [native / name for name in ["Cargo.toml", "Cargo.lock", "build.rs"]]
    report["source_inputs_sha256"] = {file.relative_to(native).as_posix(): hashlib.sha256(file.read_bytes()).hexdigest() for file in inputs}
    if sys.platform != "win32":
        report["os_release"] = Path("/etc/os-release").read_text()
        for name in ["cpu.max", "memory.max"]:
            path = Path("/sys/fs/cgroup") / name
            if path.exists(): report[name] = path.read_text().strip()
    try:
        for repetition in range(args.repetitions):
            run = output / f"run-{repetition+1}"; run.mkdir()
            for scenario in args.scenarios:
                print(f"MEASURE {scenario} run {repetition+1}", flush=True)
                record = one(binary, owner, scenario, args.seconds, run)
                report["checks"].append({"scenario": scenario, "run": repetition+1,
                                         "exit_code": record["exit_code"], "artifact": str((run/f"{scenario}.json").relative_to(output))})
                (output / "manifest.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    finally:
        (output / "manifest.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
