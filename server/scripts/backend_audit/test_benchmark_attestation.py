"""Exercise the fail-closed benchmark entry point with a deterministic Docker fixture."""

from __future__ import annotations

import argparse
import copy
import io
import json
import os
import socket
import subprocess
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import run_benchmark
from probe_identity import api_target

SHA = "a" * 40
API_ID = "b" * 64
PROBE_ID = "c" * 64
API_IMAGE = f"sha256:{'d' * 64}"
PROBE_IMAGE = f"sha256:{'e' * 64}"
NETWORK = "ab" * 32
RUN = "f" * 32
START = "2026-12-11T21:59:01.100000000Z"
END = "2026-12-11T21:59:03.100000000Z"


class BenchmarkAttestationTests(unittest.TestCase):
    def run_fixture(self, fault: str = "") -> tuple[int, dict, list, bool]:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        workspace = Path(temp.name)
        (workspace / "compose.yaml").write_text("services: {}", encoding="utf-8")
        output = workspace / "output"
        api_name = "/audit-api-test-1"
        name = f"orbitchat-audit-{RUN}"
        initial = {
            "container_image_ids": {api_name: API_IMAGE, "benchmark": PROBE_IMAGE},
            "declared_image_ids": {"api-test": API_IMAGE, "backend-test": PROBE_IMAGE},
            "image_repo_digests_by_id": {API_IMAGE: [], PROBE_IMAGE: []},
            "image_revisions_by_id": {API_IMAGE: SHA, PROBE_IMAGE: SHA},
            "fixture_containers": {
                api_name: {
                    "id": API_ID,
                    "service": "api-test",
                    "image_id": API_IMAGE,
                    "addresses": ["172.30.0.10"],
                    "started_at": START,
                    "restart_count": 0,
                    "configuration_sha256": "1" * 64,
                }
            },
            "network_identity": {"name": "audit_test", "id": NETWORK},
            "probe_service": {"environment_sha256": run_benchmark.sha256(b"{}"), "mounts": []},
        }
        later = copy.deepcopy(initial)
        if fault == "missing-revision":
            initial["image_revisions_by_id"][PROBE_IMAGE] = None
        if fault == "replaced-api":
            later["fixture_containers"][api_name]["id"] = "9" * 64
        events = [
            {
                "Type": "network",
                "Action": "connect",
                "timeNano": 1797026341000000000,
                "Actor": {"ID": NETWORK, "Attributes": {"container": PROBE_ID}},
            },
            {
                "Type": "container",
                "Action": "start",
                "timeNano": 1797026341100000000,
                "Actor": {"ID": PROBE_ID, "Attributes": {}},
            },
            {
                "Type": "container",
                "Action": "die",
                "timeNano": 1797026343100000000,
                "Actor": {"ID": PROBE_ID, "Attributes": {"exitCode": "0"}},
            },
        ]
        events.insert(
            0,
            {
                "Type": "container",
                "Action": "create",
                "timeNano": 1797026340900000000,
                "Actor": {"ID": PROBE_ID, "Attributes": {}},
            },
        )
        events.insert(
            -1,
            {
                "Type": "network",
                "Action": "disconnect",
                "timeNano": 1797026343100000000,
                "Actor": {"ID": NETWORK, "Attributes": {"container": PROBE_ID}},
            },
        )
        events[-1]["timeNano"] += 1000000
        if fault == "missing-events":
            events.pop(2)
        if fault == "missing-attachment":
            events.pop(1)
        if fault == "api-restarted":
            events.insert(
                1,
                {
                    "Type": "container",
                    "Action": "restart",
                    "timeNano": 1797026342100000000,
                    "Actor": {"ID": API_ID, "Attributes": {}},
                },
            )
        if fault == "probe-updated":
            events.insert(
                -1,
                {
                    "Type": "container",
                    "Action": "update",
                    "timeNano": 1797026342100000000,
                    "Actor": {"ID": PROBE_ID, "Attributes": {}},
                },
            )
        if fault == "network-changed":
            events.insert(
                1,
                {
                    "Type": "network",
                    "Action": "connect",
                    "timeNano": 1797026342100000000,
                    "Actor": {"ID": NETWORK, "Attributes": {"container": "2" * 64}},
                },
            )
        state = {
            "Status": "exited",
            "Running": False,
            "OOMKilled": False,
            "ExitCode": 7 if fault == "exit-mismatch" else 0,
            "StartedAt": START,
            "FinishedAt": END,
        }
        inspect = {
            "Id": PROBE_ID,
            "Name": "/" + name,
            "Image": API_IMAGE if fault == "wrong-image" else PROBE_IMAGE,
            "State": state,
            "RestartCount": 0,
            "Config": {
                "Cmd": ["python", "/audit/benchmark.py"],
                "Labels": {
                    "com.docker.compose.project": "audit",
                    "com.docker.compose.service": "backend-test",
                    "com.docker.compose.oneoff": "True",
                    "org.opencontainers.image.revision": SHA,
                    "io.orbitchat.audit.run": RUN,
                    "io.orbitchat.audit.source": SHA,
                },
                "Env": [],
            },
            "Mounts": [
                {
                    "Type": "bind",
                    "Source": str(Path(run_benchmark.__file__).resolve().parent),
                    "Destination": "/audit",
                    "RW": False,
                }
            ],
            "HostConfig": {
                "NetworkMode": "audit_test",
                "Memory": 0,
                "NanoCpus": 0,
                "CpuQuota": 0,
                "CpuPeriod": 0,
            },
        }
        if fault == "probe-extra-hosts":
            inspect["HostConfig"]["ExtraHosts"] = ["api-test:172.30.0.99"]
        commands = []

        def capture(command, _workspace):
            if command[:2] == ["git", "rev-parse"]:
                return SHA.encode()
            if command[0] == "git":
                return b""
            if command[:2] == ["docker", "inspect"]:
                if fault == "missing-probe":
                    raise subprocess.CalledProcessError(1, command)
                return json.dumps([inspect]).encode()
            if command[:2] == ["docker", "events"]:
                return "\n".join(map(json.dumps, events)).encode()
            if command[:2] == ["docker", "rm"]:
                commands.append(command)
                return b""
            raise AssertionError(command)

        def launch(command, **_kwargs):
            commands.append(command)
            inspect["Config"]["Env"] = [
                part for part in command if part.startswith(("ORBITCHAT_", "DISABLE_TELEMETRY="))
            ]
            if fault == "process-error":
                raise OSError("mock attached process failure")
            return subprocess.CompletedProcess(command, 0)

        def sample(_workspace, _containers, _run_id, _interval, _done, result, output_dir):
            (output_dir / "docker-stats.jsonl").write_text("{}\n", encoding="utf-8")
            result.append(0)

        args = argparse.Namespace(
            workspace=workspace,
            output_dir=output,
            kind="rest",
            operations=2,
            repeats=1,
            seed_rows=10,
            subscribers=1,
            stats_interval=0.1,
            project_name="audit",
            compose_file=[Path("compose.yaml")],
            timeout=15,
        )
        with (
            patch("run_benchmark.uuid4", return_value=SimpleNamespace(hex=RUN)),
            patch(
                "run_benchmark.compose_environment",
                side_effect=[(initial, [API_ID]), (later, [API_ID])],
            ),
            patch("run_benchmark.check_output", side_effect=capture),
            patch("run_benchmark.subprocess.run", side_effect=launch),
            patch("run_benchmark.collect_stats", side_effect=sample),
            patch("run_benchmark.summarize_run", return_value={"run_id": RUN}),
            redirect_stdout(io.StringIO()),
        ):
            status = run_benchmark.run(args)
        meta = json.loads((output / "metadata.json").read_text(encoding="utf-8"))
        return status, meta, commands, (output / "summary.json").exists()

    def test_requires_observed_container_and_both_lifecycle_anchors_for_pass(self) -> None:
        status, metadata, commands, summary = self.run_fixture()
        self.assertEqual(status, 0, metadata.get("error"))
        self.assertTrue(summary)
        self.assertEqual(metadata.get("attestation", {}).get("probe", {}).get("id"), PROBE_ID)
        self.assertEqual(metadata["attestation"]["probe"]["image_id"], PROBE_IMAGE)
        self.assertIn("--name", commands[0])
        self.assertNotIn("--rm", commands[0])

    def test_mismatch_and_absent_attestation_fail_without_summary(self) -> None:
        for fault in (
            "wrong-image",
            "missing-revision",
            "missing-probe",
            "replaced-api",
            "missing-events",
            "missing-attachment",
            "api-restarted",
            "probe-updated",
            "probe-extra-hosts",
            "network-changed",
            "exit-mismatch",
        ):
            with self.subTest(fault=fault):
                status, metadata, _, summary = self.run_fixture(fault)
                self.assertEqual(status, 1)
                self.assertEqual(metadata["status"], "FAILED")
                self.assertFalse(summary)

    def test_owned_container_is_removed_on_attached_process_error(self) -> None:
        status, metadata, commands, summary = self.run_fixture("process-error")
        self.assertEqual(status, 1)
        self.assertEqual(metadata["status"], "FAILED")
        self.assertFalse(summary)
        self.assertIn(["docker", "rm", "-f", PROBE_ID], commands)

    def test_existing_run_directory_is_never_reused(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary)
            (path / "metadata.json").write_text("old", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "already exists"):
                run_benchmark.run(argparse.Namespace(workspace=path, output_dir=path))
            self.assertEqual((path / "metadata.json").read_text(encoding="utf-8"), "old")

    def test_api_resolution_rejects_an_address_outside_the_attested_set(self) -> None:
        with (
            patch.dict(os.environ, {"ORBITCHAT_AUDIT_EXPECTED_API": "172.30.0.10"}),
            patch(
                "probe_identity.socket.getaddrinfo",
                return_value=[(socket.AF_INET, socket.SOCK_STREAM, 6, "", ("172.30.0.99", 8000))],
            ),
            self.assertRaisesRegex(RuntimeError, "differs from attested"),
        ):
            api_target()
