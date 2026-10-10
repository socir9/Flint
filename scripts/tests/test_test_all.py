"""Execute local entry points against fake Docker; never touch actual stacks."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class LocalEntryPointTests(unittest.TestCase):
    def run_entry(self, backend_exit, cleanup=False, project=None, delete_data=False):
        with tempfile.TemporaryDirectory(prefix="orbitchat-runner-test-") as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            windows = os.name == "nt"
            filename = ("clean-test-env.ps1" if windows else "clean-test-env.sh") if cleanup else ("test-all.ps1" if windows else "test-all.sh")
            shutil.copy2(ROOT / "scripts" / filename, root / "scripts" / filename)
            program = root / "docker-probe.py"
            program.write_text(
                "import json,os,sys\nfrom pathlib import Path\n"
                "p=Path(os.environ['ORBITCHAT_PROBE_LOG'])\n"
                "with p.open('a') as f: f.write(json.dumps(sys.argv[1:])+'\\n')\n"
                "sys.exit(int(os.environ['ORBITCHAT_PROBE_EXIT']) if 'backend-test' in sys.argv else 0)\n",
                encoding="utf-8")
            executable = root / ("docker.cmd" if windows else "docker")
            executable.write_text(
                '@echo off\r\n"%ORBITCHAT_PROBE_PYTHON%" "%ORBITCHAT_PROBE_PROGRAM%" %*\r\nexit /b %errorlevel%\r\n' if windows else
                '#!/bin/sh\nexec "$ORBITCHAT_PROBE_PYTHON" "$ORBITCHAT_PROBE_PROGRAM" "$@"\n', encoding="utf-8")
            if not windows:
                executable.chmod(0o700)
            import sys
            log = root / "commands.jsonl"
            env = {**os.environ, "PATH": str(root) + os.pathsep + os.environ["PATH"],
                   "ORBITCHAT_PROBE_PYTHON": sys.executable, "ORBITCHAT_PROBE_PROGRAM": str(program),
                   "ORBITCHAT_PROBE_LOG": str(log), "ORBITCHAT_PROBE_EXIT": str(backend_exit)}
            command = (["pwsh", "-NoProfile", "-File", str(root / "scripts" / filename)] if windows else
                       ["sh", str(root / "scripts" / filename)])
            if cleanup:
                command += (["-Project", project] if windows else [project])
                if delete_data:
                    command += ["-DeleteTestData" if windows else "--delete-test-data"]
            result = subprocess.run(command, env=env, cwd=temporary, capture_output=True, text=True, timeout=30)
            return result.returncode, [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []

    def test_backend_failure_propagates_and_native_suite_is_not_started(self):
        code, commands = self.run_entry(7)
        self.assertEqual(code, 7)
        self.assertEqual(len(commands), 2)
        self.assertIn("backend-test", commands[0])
        self.assertIn("down", commands[1])
        self.assertNotIn("--volumes", commands[1])
        self.assertNotIn("--remove-orphans", commands[1])
        self.assertEqual(commands[0][commands[0].index("-p") + 1], commands[1][commands[1].index("-p") + 1])

    def test_success_runs_backend_without_retired_client_and_stops_only_its_project(self):
        code, commands = self.run_entry(0)
        self.assertEqual(code, 0)
        self.assertEqual(len(commands), 2)
        self.assertIn("backend-test", commands[0])
        self.assertIn("--cov-fail-under=90", commands[0])
        self.assertIn("down", commands[1])
        self.assertFalse(any("native-quality" in command for command in commands))
        projects = {command[command.index("-p") + 1] for command in commands}
        self.assertEqual(len(projects), 1)
        self.assertTrue(next(iter(projects)).startswith("orbitchat-suite-"))

    def test_cleanup_refuses_an_unrelated_project_before_calling_docker(self):
        code, commands = self.run_entry(0, cleanup=True, project="production")
        self.assertNotEqual(code, 0)
        self.assertEqual(commands, [])

    def test_cleanup_preserves_data_by_default_and_deletes_only_explicit_test_data(self):
        for delete_data in [False, True]:
            code, commands = self.run_entry(0, cleanup=True, project="orbitchat-suite-owned", delete_data=delete_data)
            self.assertEqual(code, 0)
            self.assertEqual(len(commands), 1)
            self.assertIn("compose.test.yaml", commands[0])
            self.assertNotIn("compose.yaml", commands[0])
            self.assertNotIn("compose.e2e.yaml", commands[0])
            self.assertNotIn("--remove-orphans", commands[0])
            self.assertEqual("--volumes" in commands[0], delete_data)


if __name__ == "__main__":
    unittest.main()
