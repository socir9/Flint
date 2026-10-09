"""Runner failure/isolation contracts: no builds, secrets, hosts or services."""
import importlib.util
import io
import os
from pathlib import Path
import tempfile
import unittest


SCRIPTS = Path(__file__).resolve().parent


class ToolingRunnerTests(unittest.TestCase):
    def runner(self):
        spec = importlib.util.spec_from_file_location("tooling_runner", SCRIPTS / "run-tooling-tests.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_failed_test_is_nonzero_and_records_each_case_duration(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "test_probe.py").write_text(
                "import unittest\nclass Probe(unittest.TestCase):\n"
                " def test_rejection(self): self.assertEqual(1, 2)\n", encoding="utf-8")
            code, cases = self.runner().run_tests(root, ["test_probe.py"], stream=io.StringIO())
            self.assertEqual(code, 1)
            self.assertEqual(cases[0]["status"], "FAIL")
            self.assertGreaterEqual(cases[0]["seconds"], 0)

    def test_suite_selection_keeps_credentials_explicit_and_platform_guards(self):
        module = self.runner()
        selected = module.selected_files("linux")
        self.assertNotIn("test_installer_signing.py", selected)
        self.assertNotIn("test_private_release_key.py", selected)
        self.assertIn("test_activate_native_feed.py", selected)
        self.assertIn("test_installer_harness.py", module.selected_files("win32"))
        self.assertIn("test_synthetic_update_pair.py", selected)
        self.assertEqual(len(selected), len(set(selected)))
        all_files = {path.name for path in SCRIPTS.glob("test_*.py")}
        self.assertEqual(set(module.CLASSIFICATIONS), all_files)

    def test_passing_and_skipped_tests_are_distinguished(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "test_probe.py").write_text(
                "import unittest\nclass Probe(unittest.TestCase):\n"
                " def test_ok(self): self.assertEqual(1, 1)\n"
                " @unittest.skip('other platform')\n def test_skip(self): pass\n", encoding="utf-8")
            code, cases = self.runner().run_tests(root, ["test_probe.py"], stream=io.StringIO())
            self.assertEqual(code, 0)
            self.assertEqual({case["status"] for case in cases}, {"PASS", "SKIP"})
            self.assertTrue(next(case for case in cases if case["status"] == "SKIP")["reason"])

    def test_failed_subtest_and_class_setup_are_not_lost_from_evidence(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "test_probe.py").write_text(
                "import unittest\nclass Probe(unittest.TestCase):\n"
                " def test_matrix(self):\n"
                "  with self.subTest(value=1): self.assertEqual(1, 2)\n"
                "class BrokenSetup(unittest.TestCase):\n"
                " @classmethod\n def setUpClass(cls): raise RuntimeError('fixture failed')\n"
                " def test_never_reached(self): pass\n", encoding="utf-8")
            code, cases = self.runner().run_tests(root, ["test_probe.py"], stream=io.StringIO())
            self.assertEqual(code, 1)
            self.assertEqual(len(cases), 2)
            self.assertTrue(all(case["status"] == "FAIL" for case in cases))

    def test_import_failure_is_failed_evidence_and_other_modules_still_run(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "test_bad.py").write_text("raise ImportError('fixture unavailable')\n")
            (root / "test_good.py").write_text(
                "import unittest\nclass Good(unittest.TestCase):\n"
                " def test_ok(self): self.assertTrue(True)\n")
            code, cases = self.runner().run_tests(root, ["test_bad.py", "test_good.py"], stream=io.StringIO())
            self.assertEqual(code, 1)
            self.assertEqual({case["status"] for case in cases}, {"FAIL", "PASS"})
            self.assertIn("import", cases[0]["test"])

    def test_environment_working_directory_and_argv_cannot_contaminate_next_case(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "test_probe.py").write_text(
                "import os,sys,unittest\nclass Probe(unittest.TestCase):\n"
                " def test_a_changes(self):\n"
                "  os.environ['ORBITCHAT_RUNNER_LEAK']='yes'\n"
                "  os.chdir('/')\n  sys.argv.append('leaked-argument')\n"
                " def test_b_isolated(self):\n"
                "  self.assertNotIn('ORBITCHAT_RUNNER_LEAK',os.environ)\n"
                "  self.assertNotIn('leaked-argument',sys.argv)\n")
            cwd = os.getcwd()
            try:
                code, cases = self.runner().run_tests(root, ["test_probe.py"], stream=io.StringIO())
                self.assertEqual(code, 0)
                self.assertEqual(os.getcwd(), cwd)
            finally:
                os.environ.pop("ORBITCHAT_RUNNER_LEAK", None)
                os.chdir(cwd)


if __name__ == "__main__":
    unittest.main()
