"""Offline regression tests for the audit tool command-line interfaces."""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import pypi_inventory

TOOLS = Path(__file__).parent
START = "2026-12-11T18:17:00+00:00"
FIXTURE = "2026-12-11T18:17:01+00:00"
STATS_TIME = "2026-12-11T18:17:02+00:00"
COMPLETE = "2026-12-11T18:17:03+00:00"
END = "2026-12-11T18:17:04+00:00"


def write_rows(path: Path, rows: list[dict]) -> None:
    path.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")


class MeasurementToolTests(unittest.TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)

    def prepare_run(self, run_id: str, kind: str, values: list[str], latency: int) -> Path:
        run = self.directory / run_id
        run.mkdir()
        (run / "metadata.json").write_text(
            json.dumps(
                {
                    "run_id": run_id,
                    "kind": kind,
                    "started_utc": START,
                    "finished_utc": END,
                    "benchmark_exit_code": 0,
                    "docker_stats_exit_code": 0,
                }
            ),
            encoding="utf-8",
        )
        latency_row = (
            {
                "kind": "http",
                "method": "GET",
                "concurrency": 1,
                "ms": [latency],
                "req_s": 1,
                "pg_activity": [],
            }
            if kind == "rest"
            else {"kind": "ws_live", "ms": [latency]}
        )
        write_rows(
            run / "benchmark.jsonl",
            [
                {"run_id": run_id, "utc": FIXTURE, "kind": "fixture", "channels": 1},
                {"run_id": run_id, "utc": STATS_TIME, **latency_row},
                {"run_id": run_id, "utc": COMPLETE, "kind": "complete"},
            ],
        )
        write_rows(
            run / "docker-stats.jsonl",
            [
                {
                    "run_id": run_id,
                    "observed_utc": STATS_TIME,
                    "Name": "api-test",
                    "CPUPerc": "1.5%",
                    "MemUsage": f"{usage} / 16GiB",
                    "BlockIO": "0B / 0B",
                    "NetIO": "0B / 0B",
                }
                for usage in values
            ],
        )
        return run

    def summarize(self, run: Path) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(TOOLS / "summarize_benchmark.py"), "--run-dir", str(run)],
            text=True,
            capture_output=True,
            check=False,
        )

    def test_selects_requested_run_and_compares_memory_numerically(self) -> None:
        rest = self.prepare_run("rest-a", "rest", ["9B", "100B", "999B"], 7)
        ws = self.prepare_run("ws-b", "ws", ["995MiB", "1.5GiB"], 11)
        first = self.summarize(rest)
        second = self.summarize(ws)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(second.returncode, 0, second.stderr)
        rest_summary = json.loads(first.stdout)
        ws_summary = json.loads(second.stdout)
        self.assertEqual(rest_summary["run_id"], "rest-a")
        self.assertEqual(rest_summary["resources"]["api-test"]["peak_ram_bytes"], 999)
        self.assertEqual(rest_summary["http"][0]["median_ms"], 7)
        self.assertEqual(ws_summary["run_id"], "ws-b")
        self.assertEqual(ws_summary["resources"]["api-test"]["peak_ram_bytes"], 1_610_612_736)
        self.assertEqual(ws_summary["ws_live"]["median_ms"], 11)

    def test_rejects_missing_stale_cross_run_and_failed_benchmark_data(self) -> None:
        run = self.prepare_run("rest-a", "rest", ["1MiB"], 7)
        stats = run / "docker-stats.jsonl"
        original = stats.read_text(encoding="utf-8")
        for text, expected in (
            (None, "docker-stats.jsonl"),
            (original.replace("rest-a", "other-run"), "run_id"),
            (original.replace(STATS_TIME, "2026-12-10T18:17:02+00:00"), "time window"),
        ):
            with self.subTest(error=expected):
                if text is None:
                    stats.unlink()
                else:
                    stats.write_text(text, encoding="utf-8")
                result = self.summarize(run)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(expected, result.stderr)
        stats.write_text(original, encoding="utf-8")
        metadata = run / "metadata.json"
        content = metadata.read_text(encoding="utf-8").replace(
            '"benchmark_exit_code": 0', '"benchmark_exit_code": 17'
        )
        metadata.write_text(content, encoding="utf-8")
        result = self.summarize(run)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("benchmark exited with status 17", result.stderr)

    def test_inventory_preserves_historical_hashes_and_rejects_destination_reuse(self) -> None:
        project = self.directory / "server"
        project.mkdir()
        (project / "pyproject.toml").write_text(
            '[project]\ndependencies=["demo>=1"]\n[dependency-groups]\ndev=[]\n'
            "[tool.uv]\nconstraint-dependencies=[]\n",
            encoding="utf-8",
        )
        (project / "uv.lock").write_text(
            '[[package]]\nname="demo"\nversion="1.0"\n',
            encoding="utf-8",
        )
        original = self.directory / "archive"
        original.mkdir()
        files = [original / "pypi-releases.json", original / "python-zaleznosci.csv"]
        for file in files:
            file.write_bytes(b"historical snapshot")
        before = [hashlib.sha256(file.read_bytes()).hexdigest() for file in files]
        arguments = [
            "--server-dir",
            str(project),
            "--python-version",
            "3.12.13",
            "--output-dir",
            str(self.directory / "current"),
        ]
        pypi = {
            "releases": {
                "2.0": [
                    {
                        "yanked": False,
                        "requires_python": ">=3.9",
                        "upload_time_iso_8601": "2025-01-01T00:00:00Z",
                    }
                ]
            },
        }
        with patch("pypi_inventory.load_pypi_metadata", return_value=pypi) as query:
            self.assertEqual(pypi_inventory.main(arguments), 0)
            first_queries = query.call_count
            self.assertEqual(pypi_inventory.main(arguments), 2)
            self.assertEqual(query.call_count, first_queries)
        self.assertEqual([hashlib.sha256(file.read_bytes()).hexdigest() for file in files], before)
        inventory = json.loads(
            (self.directory / "current/pypi-releases.json").read_text(
                encoding="utf-8",
            )
        )
        self.assertIn("observed_utc", inventory)
        self.assertEqual(inventory["python_version"], "3.12.13")
        demo = next(row for row in inventory["packages"] if row["name"] == "demo")
        self.assertEqual(demo["latest_stable"], "2.0")


if __name__ == "__main__":
    unittest.main()
