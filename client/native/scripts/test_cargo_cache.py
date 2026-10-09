"""Warm Cargo reuse must serialize the entire verifier, not only compilation."""
import os
import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import shutil
import json

SCRIPT = Path(__file__).with_name("run-with-cargo-cache.py")


@unittest.skipUnless(sys.platform == "linux" and Path("/.dockerenv").is_file(), "Owned Linux guest required")
class CargoCacheTests(unittest.TestCase):
    def test_source_change_is_recorded_as_failed_outer_process_evidence(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            native = root / "native"
            (native / "scripts").mkdir(parents=True)
            (native / "rust").mkdir()
            script = native / "scripts/cache.py"
            shutil.copy2(SCRIPT, script)
            source = native / "rust/lib.rs"
            source.write_text("const INPUT: u8 = 1;\n")
            tools = root / "bin"
            tools.mkdir()
            for name in ["rustc", "pkg-config"]:
                file = tools / name
                file.write_text("#!/bin/sh\nprintf 'owned compiler fixture\\n'\n")
                file.chmod(0o700)
            evidence = root / "evidence.json"
            recorder = SCRIPT.parents[3] / ".github/scripts/test-evidence.mjs"
            program = "from pathlib import Path; Path(" + repr(str(source)) + ").write_text('const INPUT: u8 = 2;\\n')"
            env = {**os.environ, "PATH": str(tools) + os.pathsep + os.environ["PATH"],
                   "CARGO_TARGET_DIR": str(root / "cache")}
            result = subprocess.run(["node", str(recorder), "run", str(evidence), "--", sys.executable,
                                     str(script), "--", sys.executable, "-c", program],
                                    env=env, capture_output=True, text=True, timeout=30)
            self.assertEqual(result.returncode, 1)
            record = json.loads(evidence.read_text())
            self.assertEqual(record["result"], "FAIL")
            self.assertEqual(record["exitCode"], 1)

    def test_content_namespace_changes_even_when_source_mtime_is_preserved(self):
        spec = importlib.util.spec_from_file_location("cargo_cache", SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "rust").mkdir()
            source = root / "rust/lib.rs"
            source.write_text("const INPUT: u8 = 1;\n")
            timestamp = source.stat().st_mtime_ns
            before = module.source_key(root, "compiler A", {})
            source.write_text("const INPUT: u8 = 2;\n")
            os.utime(source, ns=(timestamp, timestamp))
            self.assertNotEqual(before, module.source_key(root, "compiler A", {}))
            self.assertNotEqual(before, module.source_key(root, "compiler B", {}))

    def test_child_failure_propagates_and_lock_is_released(self):
        with tempfile.TemporaryDirectory() as temporary:
            env = {**os.environ, "CARGO_TARGET_DIR": temporary}
            command = [sys.executable, str(SCRIPT), "--", sys.executable, "-c", "raise SystemExit(7)"]
            result = subprocess.run(command, env=env, capture_output=True, timeout=20)
            self.assertEqual(result.returncode, 7)
            command[-1] = "raise SystemExit(0)"
            self.assertEqual(subprocess.run(command, env=env, capture_output=True, timeout=20).returncode, 0)

    def test_existing_owner_lock_delays_execution_until_release(self):
        import fcntl
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            with (root / ".orbitchat-verification.lock").open("a+") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                marker = root / "child-ran"
                program = "from pathlib import Path; Path(" + repr(str(marker)) + ").write_text('ran')"
                child = subprocess.Popen([sys.executable, str(SCRIPT), "--", sys.executable, "-c", program],
                                         env={**os.environ, "CARGO_TARGET_DIR": temporary},
                                         stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                try:
                    with self.assertRaises(subprocess.TimeoutExpired):
                        child.communicate(timeout=0.2)
                    self.assertFalse(marker.exists())
                    fcntl.flock(lock, fcntl.LOCK_UN)
                    child.communicate(timeout=20)
                    self.assertEqual(child.returncode, 0)
                    self.assertEqual(marker.read_text(), "ran")
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.communicate()


if __name__ == "__main__":
    unittest.main()
