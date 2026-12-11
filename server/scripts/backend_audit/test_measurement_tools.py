"""Offline regression tests for the audit tool command-line interfaces."""

from __future__ import annotations

import hashlib
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import pypi_inventory
from run_benchmark import compose_environment
from summarize_benchmark import summarize_run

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

    def summarize(self, run: Path, *, legacy: bool = True) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                sys.executable,
                str(TOOLS / "summarize_benchmark.py"),
                "--legacy-run-dir" if legacy else "--run-dir",
                str(run),
            ],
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

    def test_strict_readback_does_not_infer_legacy_from_missing_metadata(self) -> None:
        run = self.prepare_run("claimed-modern-with-no-proof", "rest", ["1MiB"], 7)
        checked = self.summarize(run, legacy=False)
        self.assertNotEqual(checked.returncode, 0)
        self.assertIn("verified container attestation", checked.stderr)
        legacy = self.summarize(run)
        self.assertEqual(legacy.returncode, 0, legacy.stderr)
        self.assertEqual(json.loads(legacy.stdout)["attestation"], "legacy-unverified")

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

    def test_summary_rejects_output_changed_after_attestation(self) -> None:
        run = self.prepare_run("modern", "rest", ["1MiB"], 7)
        benchmark = run / "benchmark.jsonl"
        rows = [json.loads(row) for row in benchmark.read_text().splitlines()]
        rows[0]["api_target"] = {"host": "api-test", "addresses": ["172.30.0.10"]}
        write_rows(benchmark, rows)
        path = run / "metadata.json"
        metadata = json.loads(path.read_text(encoding="utf-8"))
        network = {"id": "d" * 64}
        image = f"sha256:{'5' * 64}"
        fixture = {
            "api": {
                "id": "c" * 64,
                "service": "api-test",
                "image_id": image,
                "addresses": ["172.30.0.10"],
                "configuration_sha256": "e" * 64,
            }
        }
        events = [
            [10, "network", "connect", network["id"], "b" * 64],
            [11, "container", "start", "b" * 64, None],
            [12, "container", "die", "b" * 64, "0"],
        ]
        metadata.update(
            git_sha="a" * 40,
            status="PASS",
            attestation_required=True,
            configuration={
                "container_image_ids": {"benchmark": image, "api": image},
                "image_revisions_by_id": {image: "a" * 40},
                "fixture_containers": fixture,
                "network_identity": network,
            },
            attestation={
                "run_id": "modern",
                "source_revision": "a" * 40,
                "probe": {
                    "id": "b" * 64,
                    "image_id": image,
                    "exit_code": 0,
                    "configuration_sha256": "e" * 64,
                    "start_ns": 11,
                    "exit_ns": 12,
                    "events": events,
                    "events_sha256": hashlib.sha256(
                        json.dumps(events, sort_keys=True, separators=(",", ":")).encode()
                    ).hexdigest(),
                },
                "fixture": fixture,
                "network": network,
                "inputs_sha256": {
                    name: hashlib.sha256((run / name).read_bytes()).hexdigest()
                    for name in ("benchmark.jsonl", "docker-stats.jsonl")
                },
            },
        )
        path.write_text(json.dumps(metadata), encoding="utf-8")
        self.assertEqual(self.summarize(run, legacy=False).returncode, 0)
        original_open = Path.open
        different_view = benchmark.read_text().replace('"ms": [7]', '"ms": [700]')

        def racing_open(file, mode="r", *args, **kwargs):
            if file == benchmark and mode == "r":
                return io.StringIO(different_view)
            return original_open(file, mode, *args, **kwargs)

        with patch.object(Path, "open", racing_open):
            self.assertEqual(summarize_run(run)["http"][0]["median_ms"], 7)
        stats = run / "docker-stats.jsonl"
        stats.write_text(
            stats.read_text(encoding="utf-8").replace("1MiB", "9MiB"), encoding="utf-8"
        )
        result = self.summarize(run, legacy=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("inputs do not match the attestation", result.stderr)

    def test_benchmark_rejects_stale_live_compose_configuration(self) -> None:
        # A normal deployment was restarted with the previous fixture settings.
        # The project, network name and container names all still match.
        project = "audit"
        network = f"{project}_test"
        compose = ["docker", "compose", "-p", project]
        env = {
            "ORBITCHAT_ENVIRONMENT": "test",
            "ORBITCHAT_DATABASE_URL": "postgresql+asyncpg://test@postgres-test:5432/db",
            "ORBITCHAT_REDIS_URL": "redis://redis-test:6379/1",
            "ORBITCHAT_MINIO_ENDPOINT": "minio-test:9000",
        }
        dependencies = {"postgres-test", "redis-test", "minio-test", "livekit-test"}
        services = {kind: {"networks": {"test": {}}} for kind in dependencies}
        services["api-test"] = {"networks": {"test": {}}, "environment": env}
        services["backend-test"] = {
            "networks": {"test": {}},
            "environment": {**env, "ORBITCHAT_RUN_INTEGRATION": "1"},
        }
        model = {
            "name": project,
            "networks": {"test": {"name": network, "internal": True}},
            "services": services,
        }
        actual = []
        for service in sorted(dependencies | {"api-test"}):
            actual.append(
                {
                    "Id": service,
                    "Name": f"/{project}-{service}-1",
                    "Image": "sha256:test-image",
                    "Config": {
                        "Labels": {
                            "com.docker.compose.project": project,
                            "com.docker.compose.service": service,
                            "com.docker.compose.config-hash": "old"
                            if service == "api-test"
                            else "new",
                        },
                        "Env": [
                            f"{name}={value.replace('/1', '/0')}" for name, value in env.items()
                        ]
                        if service == "api-test"
                        else [],
                    },
                    "State": {"Running": True},
                    "HostConfig": {"NetworkMode": network},
                    "NetworkSettings": {"Networks": {network: {"Aliases": [service]}}},
                    "Mounts": [],
                }
            )

        def fake_docker(cmd: list[str], _cwd: Path) -> bytes:
            if cmd == [*compose, "config", "--format", "json"]:
                return json.dumps(model).encode()
            if cmd == [*compose, "config", "--hash", "*"]:
                return "\n".join(f"{name} new" for name in services).encode()
            if cmd == [*compose, "ps", "--status", "running", "-q"]:
                return "\n".join(row["Id"] for row in actual).encode()
            if cmd[:2] == ["docker", "inspect"]:
                if "--format" in cmd:
                    return "\n".join(f"{row['Name']} {row['Image']}" for row in actual).encode()
                return json.dumps(actual).encode()
            if cmd == ["docker", "network", "inspect", network]:
                return json.dumps(
                    [
                        {
                            "Internal": True,
                            "Labels": {
                                "com.docker.compose.project": project,
                                "com.docker.compose.network": "test",
                            },
                            "Containers": {row["Id"]: {} for row in actual},
                        }
                    ]
                ).encode()
            if cmd[:3] == ["docker", "image", "inspect"]:
                if "--format" in cmd:
                    return b"sha256:test-image"
                return b'[{"RepoDigests": [], "Config": {"Labels": {}}}]'
            raise AssertionError(cmd)

        with patch("run_benchmark.check_output", side_effect=fake_docker):
            with self.assertRaisesRegex(ValueError, "api-test.*configuration"):
                compose_environment(self.directory, compose, project)
            live_api = next(row for row in actual if row["Id"] == "api-test")
            live_api["Config"]["Labels"]["com.docker.compose.config-hash"] = "new"
            with self.assertRaisesRegex(ValueError, "api-test.*configuration"):
                compose_environment(self.directory, compose, project)
            live_api["Config"]["Env"] = [f"{name}={value}" for name, value in env.items()]
            evidence, containers = compose_environment(self.directory, compose, project)
            self.assertTrue(evidence["isolated_test_network"])
            self.assertIn("api-test", containers)
            live_api["Image"] = "sha256:replaced-tag"
            with self.assertRaisesRegex(ValueError, "api-test.*image"):
                compose_environment(self.directory, compose, project)
            live_api["Image"] = "sha256:test-image"
            live_api["HostConfig"]["PortBindings"] = {"8000/tcp": [{"HostPort": "8080"}]}
            with self.assertRaisesRegex(ValueError, "api-test.*not isolated"):
                compose_environment(self.directory, compose, project)


if __name__ == "__main__":
    unittest.main()
