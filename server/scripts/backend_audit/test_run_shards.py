"""Offline regression tests for the sharded qualification runner."""

from __future__ import annotations

import json
import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from unittest.mock import patch

import run_shards

IMAGE = "sha256:example-image"
SHA = "a" * 40


class ShardRunnerTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        (self.root / "compose.yaml").write_text("services: {}\n", encoding="utf-8")
        self.args = []
        for index in (1, 2):
            file = self.root / f"shard-{index}.args"
            file.write_text(f"tests/test_demo.py::test_case_{index}\n", encoding="utf-8")
            self.args.append(file)
        self.options = run_shards.Options(
            workspace=self.root,
            output_root=self.root / "runs",
            compose_files=[self.root / "compose.yaml"],
            shard_files=self.args,
            project_prefix="audit-test",
            jobs=2,
            timeout=30,
        )
        self.commands: list[list[str]] = []

    def fixture_docker(
        self, command: list[str], _workspace: Path, log: Path, _timeout: float
    ) -> int:
        self.commands.append(command)
        log.write_text("command completed\n", encoding="utf-8")
        if "pytest" in command:
            name = log.parent.name
            index = name.split("-")[-1]
            (log.parent / "junit.xml").write_text(
                f'<testsuite tests="1" failures="0" errors="0" skipped="0">'
                f'<testcase classname="tests.test_demo" name="test_case_{index}"/>'
                "</testsuite>",
                encoding="utf-8",
            )
            with closing(sqlite3.connect(log.parent / ".coverage")) as db:
                db.execute("CREATE TABLE meta (key TEXT, value TEXT)")
                db.execute("INSERT INTO meta VALUES ('has_arcs', '1')")
                db.execute("CREATE TABLE arc (file_id INTEGER)")
                db.execute("INSERT INTO arc VALUES (1)")
                db.commit()
        if "xml" in command and "coverage" in command:
            (log.parent / "coverage.xml").write_text("<coverage/>", encoding="utf-8")
        return 0

    def execute(self, runner, identity=None) -> int:
        image = {"Id": IMAGE, "Config": {"Labels": {"org.opencontainers.image.revision": SHA}}}
        container = {"Id": "pytest-id", "Image": IMAGE, "Config": {"Labels": {}}}
        if identity:
            image["Config"]["Labels"]["org.opencontainers.image.revision"] = identity
        with (
            patch("run_shards.git_revision", return_value=SHA),
            patch("run_shards.requested_image", return_value=image),
            patch(
                "run_shards.validate_running_fixture",
                return_value={"api-test": IMAGE, "migrate-test": IMAGE},
            ),
            patch("run_shards.inspect_pytest_container", return_value=container),
            patch("run_shards.execute", side_effect=runner),
        ):
            return run_shards.run(self.options)

    def test_failed_start_cannot_combine_successful_artifacts_from_old_run(self) -> None:
        self.assertEqual(self.execute(self.fixture_docker), 0)
        old_run = next(self.options.output_root.iterdir())
        old_manifest = json.loads((old_run / "run.json").read_text(encoding="utf-8"))
        self.assertEqual(old_manifest["outcome"], "PASS")
        before = (old_run / "coverage.xml").read_bytes()
        self.commands.clear()

        def failed_launch(command, workspace, log, timeout):
            if "up" in command:
                log.write_text("fixture failed before tests\n", encoding="utf-8")
                self.commands.append(command)
                return 37
            return self.fixture_docker(command, workspace, log, timeout)

        self.assertNotEqual(self.execute(failed_launch), 0)
        new_runs = set(self.options.output_root.iterdir()) - {old_run}
        self.assertEqual(len(new_runs), 1)
        new = new_runs.pop()
        metadata = json.loads((new / "run.json").read_text(encoding="utf-8"))
        self.assertEqual(metadata["outcome"], "FAIL")
        self.assertNotEqual(metadata["run_id"], old_manifest["run_id"])
        self.assertFalse(
            any("pytest" in command or "combine" in command for command in self.commands)
        )
        self.assertEqual((old_run / "coverage.xml").read_bytes(), before)

    def test_successful_process_with_missing_or_foreign_junit_never_combines(self) -> None:
        for missing in (True, False):
            with self.subTest(missing=missing):
                self.commands.clear()

                def incomplete(command, workspace, log, timeout, *, missing=missing):
                    code = self.fixture_docker(command, workspace, log, timeout)
                    if "pytest" in command and log.parent.name == "shard-1":
                        junit = log.parent / "junit.xml"
                        if missing:
                            junit.unlink()
                        else:
                            junit.write_text(
                                junit.read_text(encoding="utf-8").replace(
                                    "test_case_1", "other_case"
                                ),
                                encoding="utf-8",
                            )
                    return code

                self.assertNotEqual(self.execute(incomplete), 0)
                self.assertFalse(any("combine" in command for command in self.commands))

    def test_unrelated_image_revision_is_rejected_before_start(self) -> None:
        self.assertNotEqual(self.execute(self.fixture_docker, "b" * 40), 0)
        self.assertEqual(self.commands, [])

    def test_workspace_contracts_are_required_and_application_overlays_rejected(self) -> None:
        contracts = {
            "type": "bind",
            "target": "/contracts",
            "source": str(self.root / "contracts"),
            "read_only": True,
        }
        artifacts = {
            "type": "bind",
            "target": "/artifacts",
            "source": str(self.root / "artifacts/backend-sync"),
        }
        app = {"volumes": [contracts, artifacts]}
        model = {
            "services": {
                "api-test": {},
                "migrate-test": {"command": ["alembic", "upgrade", "head"]},
                "backend-test": app,
            }
        }
        run_shards.validate_qualification_model(model, self.root)
        app["volumes"].append({**contracts, "target": "/app/src"})
        with self.assertRaisesRegex(ValueError, "must use the checkout contracts"):
            run_shards.validate_qualification_model(model, self.root)
        app["volumes"].pop()
        contracts["source"] = str(self.root / "foreign-contracts")
        with self.assertRaisesRegex(ValueError, "must use the checkout contracts"):
            run_shards.validate_qualification_model(model, self.root)


if __name__ == "__main__":
    unittest.main()
