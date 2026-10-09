"""Cargo artifacts must execute once with bounded UI fixture concurrency."""
import importlib.util
from pathlib import Path
import unittest
import tempfile
import sys

spec = importlib.util.spec_from_file_location("rust_runner", Path(__file__).with_name("run-rust-tests.py"))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class RustRunnerTests(unittest.TestCase):
    def artifact(self, executable, kind, name="orbitchat", test=True):
        return {"reason": "compiler-artifact", "profile": {"test": test}, "executable": executable,
                "target": {"name": name, "kind": [kind]}}

    def test_test_artifacts_are_unique_and_normal_binaries_are_not_tests(self):
        messages = [self.artifact("library-tests", "lib"), self.artifact("ui-tests", "bin"),
                    self.artifact("ui-tests", "bin"), self.artifact("application", "bin", test=False),
                    self.artifact(None, "lib"), {"reason": "build-finished", "success": True}]
        selected = runner.test_artifacts(messages)
        self.assertEqual([row["executable"] for row in selected], ["library-tests", "ui-tests"])
        self.assertEqual([row["threads"] for row in selected], [2, 1])

    def test_integration_targets_remain_selected_without_name_filters(self):
        messages = [self.artifact("api-tests", "test", "api-rust"),
                    self.artifact("updater-tests", "test", "windows-native"),
                    self.artifact("arch-tests", "test", "arch-native")]
        self.assertEqual(len(runner.test_artifacts(messages)), 3)
        self.assertTrue(all(row["threads"] == 2 for row in runner.test_artifacts(messages)))

    def test_missing_test_executable_produces_failed_stage_evidence(self):
        with tempfile.TemporaryDirectory() as temporary:
            entry = runner.run_child([str(Path(temporary) / "missing-program")], Path(temporary))
            self.assertNotEqual(entry["exit_code"], 0)
            self.assertIsNone(entry["child_exit_code"])
            self.assertEqual(entry["error"], "FileNotFoundError")

    def test_malformed_cargo_protocol_cannot_be_successful_evidence(self):
        with tempfile.TemporaryDirectory() as temporary:
            entry, _ = runner.compile_tests(Path(temporary), [sys.executable, "-c", "print('not-json')"])
            self.assertEqual(entry["child_exit_code"], 0)
            self.assertNotEqual(entry["exit_code"], 0)
            self.assertIn("protocol", entry["error"])


if __name__ == "__main__":
    unittest.main()
