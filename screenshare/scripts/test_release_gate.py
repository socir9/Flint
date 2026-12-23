import importlib.util
from pathlib import Path
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("release_gate", ROOT / ".github/scripts/release_gate.py")
gate = importlib.util.module_from_spec(spec)
assert spec.loader
spec.loader.exec_module(gate)


class ReleaseGateTests(unittest.TestCase):
    def test_scope_keeps_platforms_selective(self):
        scope = gate.classify_paths(["screenshare/android/app/src/Main.kt"])
        self.assertFalse(scope["windows"])
        self.assertFalse(scope["linux"])
        self.assertTrue(scope["android"])
        self.assertEqual(gate.required_workflows(scope), ["ScreenShare", "Android", "CodeQL – Actions, C++, Python, JVM", "Test evidence structure"])

        scope = gate.classify_paths(["server/src/orbitchat/main.py", "compose.test.yaml"])
        self.assertFalse(scope["release"])
        self.assertEqual(
            gate.required_workflows(scope),
            ["Backend", "Integration", "CodeQL – Actions, C++, Python, JVM", "Test evidence structure"],
        )

    def test_shared_native_change_selects_desktop_and_android(self):
        scope = gate.classify_paths(["screenshare/src/rtc.rs"])
        self.assertTrue(scope["windows"])
        self.assertTrue(scope["linux"])
        self.assertTrue(scope["android"])
        self.assertTrue(scope["release"])

    def test_checks_require_exact_success(self):
        runs = [
            {"name": "ScreenShare", "status": "completed", "conclusion": "success"},
            {"name": "Android", "status": "completed", "conclusion": "failure"},
        ]
        states = gate._check_runs(runs, ["ScreenShare", "Android", "Backend"])
        self.assertEqual(states["ScreenShare"], "success")
        self.assertEqual(states["Android"], "completed/failure")
        self.assertEqual(states["Backend"], "missing")

    def test_new_failure_blocks_old_success(self):
        runs = [
            dict(id=12, name="Android", status="completed", conclusion="failure"),
            dict(id=11, name="Android", status="completed", conclusion="success"),
        ]
        self.assertEqual(gate._check_runs(runs, ["Android"]), {"Android": "completed/failure"})

    def test_scope_uses_first_parent_diff(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            def run(*args):
                import subprocess
                return subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True, text=True)
            run("init", "-q")
            run("config", "user.email", "test@example.invalid")
            run("config", "user.name", "Test")
            (repo / "README.md").write_text("base\n")
            run("add", ".")
            run("commit", "-qm", "base")
            (repo / "screenshare").mkdir()
            (repo / "screenshare/client.rs").write_text("changed\n")
            run("add", ".")
            run("commit", "-qm", "client")
            sha = run("rev-parse", "HEAD").stdout.strip()
            self.assertEqual(gate.changed_files(repo, sha), ["screenshare/client.rs"])


if __name__ == "__main__":
    unittest.main()
