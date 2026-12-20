import importlib.util
import json
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone, timedelta

ROOT = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


runner = load("headless-checks")
report = load("task-report")


class WorkflowTests(unittest.TestCase):
    @unittest.skipUnless(shutil.which("cargo"), "Rust toolchain required for real Cargo freshness regression")
    def test_member_resource_source_is_fresh_until_actual_change(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "helper/src").mkdir(parents=True)
            (root / "packaging").mkdir()
            (root / "Cargo.toml").write_text('[workspace]\nmembers=["helper"]\nresolver="2"\n[profile.dev]\ndebug=0\nincremental=false\n')
            # The Windows resource compiler validates the binary name and emits
            # a bin-specific linker argument. Exercise the real updater build script.
            (root / "helper/Cargo.toml").write_text('[package]\nname="orbitchat-update"\nversion="0.0.1"\nedition="2021"\n')
            (root / "helper/src/main.rs").write_text('fn main() {}\n')
            shutil.copyfile(ROOT.parent / "update-helper/build.rs", root / "helper/build.rs")
            shared = root / "packaging/windows-version-resource.rs"
            shutil.copyfile(ROOT.parent / "packaging/windows-version-resource.rs", shared)
            def build():
                run = subprocess.run(["cargo", "build", "--offline", "--manifest-path", str(root / "Cargo.toml"),
                                      "-p", "orbitchat-update", "--message-format=json"],
                                     cwd=root, capture_output=True, text=True)
                self.assertEqual(run.returncode, 0, run.stderr)
                messages = [json.loads(line) for line in run.stdout.splitlines() if line.startswith("{")]
                return next(m["fresh"] for m in messages if m.get("reason") == "compiler-artifact" and m["target"]["kind"] == ["bin"])
            self.assertFalse(build())
            self.assertTrue(build(), "Unchanged helper must reuse its compiled artifact")
            with shared.open("a") as stream:
                stream.write("\n// Actual shared source change must invalidate the build.\n")
            self.assertFalse(build(), "Changing the shared file must still invalidate Cargo")

    def test_release_test_guard_covers_direct_flags_and_toolchain(self):
        for flags in [["--release"], ["-r"], ["--profile", "release"], ["--profile=custom"]]:
            with self.subTest(flags=flags), self.assertRaises(ValueError):
                runner.cargo_command(["cargo", "+stable", "test", *flags])
        command, timed = runner.cargo_command(["cargo", "test", "--", "--release"])
        self.assertTrue(timed)
        self.assertNotIn("--timings", command)
        self.assertEqual(command[-2:], ["--", "--release"])
        command, _ = runner.cargo_command(["cargo", "test", "--", "pattern"], True, "Compare optimized behavior", True)
        self.assertEqual(command[-4:], ["--release", "--timings", "--", "pattern"])

    def test_dry_run_uses_existing_cache_without_artifacts(self):
        import os
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            env = dict(os.environ, CARGO_TARGET_DIR=str(root / "existing-cache"))
            result = subprocess.run([sys.executable, str(ROOT / "headless-checks.py"), "--dry-run",
                                     "--evidence-dir", str(root / "receipts"), "plan", "--",
                                     "cargo", "build", "--locked", "--release", "-p", "orbitchat-update"],
                                    capture_output=True, text=True, env=env)
            self.assertEqual(result.returncode, 0, result.stderr)
            plan = json.loads(result.stdout)
            self.assertEqual(plan["target"], str((root / "existing-cache").resolve()))
            self.assertFalse(plan["executed"])
            self.assertNotIn("--timings", plan["command"])
            self.assertEqual(list(root.iterdir()), [])

    def test_target_override_cannot_bypass_cache_lock(self):
        for option in ["--target-dir", "--target-dir=elsewhere"]:
            with self.assertRaises(ValueError):
                runner.cargo_command(["cargo", "build", option, "somewhere"])

    def test_missing_executable_records_failure_without_node_dependency(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            import os
            output = root / "missing.json"
            code, _ = runner.run_recorded([str(root / "missing-program")], dict(os.environ), output, 1)
            self.assertEqual(code, 127)
            record = json.loads(output.read_text())
            self.assertEqual(record["result"], "FAIL")
            self.assertEqual(record["source"], "local-process")

    def test_real_child_failure_and_repeat_do_not_overwrite_evidence(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            command = [sys.executable, str(ROOT / "headless-checks.py"), "--target-dir", str(root / "target"),
                       "--evidence-dir", str(root / "evidence"), "--heartbeat", "0.05", "failure", "--",
                       sys.executable, "-c", "import time;time.sleep(0.15);raise SystemExit(7)"]
            first = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(first.returncode, 7, first.stderr)
            receipt = root / "evidence/failure.json"
            before = receipt.read_bytes()
            self.assertEqual(json.loads(before)["exitCode"], 7)
            self.assertIn("still running", first.stdout)
            second = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(second.returncode, 2, second.stderr)
            self.assertEqual(receipt.read_bytes(), before)
            timing = json.loads((root / "evidence/failure.timing.json").read_bytes())
            self.assertEqual(timing["exit_code"], 7)
            self.assertGreaterEqual(timing["child_wall_seconds"], 0.15)

    def test_cache_lease_prevents_overlapping_candidate_runs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            child_code = ("import importlib.util,pathlib;"
                          f"s=importlib.util.spec_from_file_location('runner',{str(ROOT / 'headless-checks.py')!r});"
                          "m=importlib.util.module_from_spec(s);s.loader.exec_module(m);"
                          f"lease=m.cache_lock(pathlib.Path({str(root)!r}),0.05);lease.__enter__();"
                          f"pathlib.Path({str(root / 'acquired')!r}).write_text('owned');lease.__exit__(None,None,None)")
            with runner.cache_lock(root, 1):
                child = subprocess.Popen([sys.executable, "-c", child_code], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                try:
                    with self.assertRaises(subprocess.TimeoutExpired):
                        child.wait(timeout=0.2)
                    self.assertFalse((root / "acquired").exists())
                except BaseException:
                    child.kill();child.communicate();raise
            output, error = child.communicate(timeout=10)
            self.assertEqual(child.returncode, 0, error)
            self.assertTrue((root / "acquired").exists())

    def test_parallel_durations_do_not_inflate_wall_time(self):
        start = datetime(2026, 1, 1, tzinfo=timezone.utc)
        rows = [{"name": str(a), "start": start + timedelta(seconds=a), "end": start + timedelta(seconds=b),
                 "seconds": b-a, "test": {"result": outcome}}
                for a,b,outcome in [(0,10,"PASS"),(5,15,"FAIL"),(20,25,"PASS")]]
        summary = report.summarize(rows, start-timedelta(seconds=5), start+timedelta(seconds=30))
        self.assertEqual(summary["command_seconds_sum"], 25)
        self.assertEqual(summary["measured_wall_seconds"], 20)
        self.assertEqual(summary["unmeasured_wall_seconds"], 15)
        self.assertEqual(summary["slowest"][1]["result"], "FAIL")

    def test_legacy_and_node_receipts_agree_and_forged_pass_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "receipt.json"
            old = {"command": ["cargo", "test"], "platform": "Linux", "started_at": "2026-01-01T00:00:00+00:00",
                   "duration_seconds": 2.5, "result": "PASS", "exit_code": 0}
            file.write_text(json.dumps(old))
            legacy = report.read_receipt(file)
            new = {"command": '["cargo","test"]', "platform": "linux", "started": "2026-01-01T00:00:00Z",
                   "finished": "2026-01-01T00:00:02.500Z", "result": "PASS", "exitCode": 0}
            file.write_text(json.dumps(new))
            current = report.read_receipt(file)
            self.assertEqual(legacy["seconds"], current["seconds"])
            self.assertEqual(legacy["test"]["platform"], current["test"]["platform"])
            new["exitCode"] = 1
            file.write_text(json.dumps(new))
            with self.assertRaises(ValueError):
                report.read_receipt(file)


if __name__ == "__main__":
    unittest.main()
