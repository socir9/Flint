"""Run pytest shards on disposable Compose projects and qualify only this run's evidence."""

from __future__ import annotations

import argparse
import json
import os
import re
import sqlite3
import subprocess
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from dataclasses import dataclass
from pathlib import Path
from uuid import uuid4
from xml.etree import ElementTree

from run_benchmark import check_output, compose_environment, now, sha256, validate_test_model

REVISION_LABEL = "org.opencontainers.image.revision"


@dataclass(frozen=True)
class Options:
    workspace: Path
    output_root: Path
    compose_files: list[Path]
    shard_files: list[Path]
    project_prefix: str
    jobs: int
    timeout: float


def write_json(path: Path, payload: dict) -> None:
    with path.open("x", encoding="utf-8") as file:
        json.dump(payload, file, indent=2)
        file.write("\n")


def git_revision(workspace: Path) -> str:
    sha = check_output(["git", "rev-parse", "--verify", "HEAD"], workspace).decode().strip()
    if not re.fullmatch(r"[a-f0-9]{40,64}", sha):
        raise ValueError("No verifiable Git revision")
    if check_output(["git", "status", "--porcelain"], workspace):
        raise ValueError("Qualification requires a clean checkout")
    return sha


def compose_command(options: Options, project: str) -> list[str]:
    cmd = ["docker", "compose", "-p", project]
    for path in options.compose_files:
        cmd.extend(("-f", str((options.workspace / path).resolve())))
    return [*cmd, "--profile", "test"]


def validate_qualification_model(model: dict, workspace: Path) -> None:
    services = model["services"]
    expected_mounts = {
        "/contracts": ((workspace / "contracts").resolve(), True),
        "/artifacts": ((workspace / "artifacts/backend-sync").resolve(), False),
    }
    for name in ("api-test", "migrate-test", "backend-test"):
        service = services[name]
        command = ["alembic", "upgrade", "head"] if name == "migrate-test" else None
        if (
            service.get("entrypoint") is not None
            or service.get("command") != command
            or service.get("working_dir")
            or service.get("volumes_from")
            or any(not key.startswith("ORBITCHAT_") for key in service.get("environment", {}))
        ):
            raise ValueError(f"{name} must use the image code and qualification command")
        mounts = service.get("volumes", [])
        if name != "backend-test":
            if mounts:
                raise ValueError(f"{name} cannot mount files over the qualification image")
            continue
        observed = {
            entry["target"]: (Path(entry["source"]).resolve(), entry.get("read_only", False))
            for entry in mounts
            if entry["type"] == "bind"
        }
        if len(mounts) != len(expected_mounts) or observed != expected_mounts:
            raise ValueError("backend-test must use the checkout contracts and standard artifacts")


def requested_image(cmd: list[str], workspace: Path, project: str) -> dict:
    model = json.loads(check_output([*cmd, "config", "--format", "json"], workspace))
    validate_test_model(model, project)
    validate_qualification_model(model, workspace)
    name = model["services"]["backend-test"].get("image")
    if not name:
        raise ValueError("Set backend-test.image to the local image built from this checkout")
    return json.loads(check_output(["docker", "image", "inspect", name], workspace))[0]


def validate_running_fixture(
    cmd: list[str], workspace: Path, project: str, image_id: str, sha: str
) -> dict[str, str]:
    evidence, _ = compose_environment(workspace, cmd, project)
    if evidence["declared_image_ids"]["backend-test"] != image_id:
        raise ValueError("The live test image no longer matches the run identity")
    api_image = evidence["declared_image_ids"]["api-test"]
    if evidence["image_revisions_by_id"][api_image] != sha:
        raise ValueError(f"api-test image label {REVISION_LABEL} must equal HEAD")
    migrations = check_output([*cmd, "ps", "-aq", "migrate-test"], workspace).decode().split()
    if len(migrations) != 1:
        raise ValueError("Expected one completed migration container in this shard")
    migration = json.loads(check_output(["docker", "inspect", migrations[0]], workspace))[0]
    labels = migration["Config"]["Labels"]
    expected_migration = evidence["configured_images"].get("migrate-test")
    if not expected_migration:
        raise ValueError("Set migrate-test.image to a local image built from this checkout")
    migration_image = json.loads(
        check_output(["docker", "image", "inspect", expected_migration], workspace)
    )[0]
    if (
        labels.get("com.docker.compose.project") != project
        or labels.get("com.docker.compose.service") != "migrate-test"
        or migration["Image"] != migration_image["Id"]
        or (migration_image["Config"].get("Labels") or {}).get(REVISION_LABEL) != sha
        or migration["State"]["Status"] != "exited"
        or migration["State"]["ExitCode"] != 0
    ):
        raise ValueError("Could not verify completed migrations on the requested revision")
    return {"api-test": api_image, "migrate-test": migration["Image"]}


def inspect_pytest_container(name: str, workspace: Path, project: str) -> dict:
    item = json.loads(check_output(["docker", "inspect", name], workspace))[0]
    labels = item["Config"]["Labels"]
    if (
        item["Name"] != f"/{name}"
        or labels.get("com.docker.compose.project") != project
        or labels.get("com.docker.compose.service") != "backend-test"
    ):
        raise ValueError("Could not verify the container that produced pytest evidence")
    return item


def execute(command: list[str], workspace: Path, log: Path, timeout: float) -> int:
    with log.open("xb") as file:
        try:
            return subprocess.run(
                command,
                cwd=workspace,
                stdout=file,
                stderr=subprocess.STDOUT,
                check=False,
                timeout=timeout,
                env={**os.environ, "DISABLE_TELEMETRY": "1"},
            ).returncode
        except subprocess.TimeoutExpired:
            file.write(b"Command exceeded its deadline.\n")
            return 124
        except OSError as error:
            file.write(f"Could not launch command: {type(error).__name__}\n".encode())
            return 126


def case_key(node: str) -> tuple[str, str]:
    module, separator, test = node.partition("::")
    if (
        not separator
        or not re.fullmatch(r"tests/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.py", module)
        or not test
    ):
        raise ValueError("Shard files must list individual pytest node IDs under tests/")
    base, _, _ = test.partition("[")
    classname, separator, _ = base.rpartition("::")
    return (
        ".".join(
            [module.removesuffix(".py").replace("/", "."), classname.replace("::", ".")]
        ).rstrip("."),
        test[len(classname) + len(separator) :],
    )


def selections(paths: list[Path]) -> list[tuple[str, Counter]]:
    seen: set[tuple[str, str]] = set()
    shards = []
    for path in paths:
        nodes = [line.strip() for line in path.read_text(encoding="utf-8-sig").splitlines()]
        expected = Counter(case_key(node) for node in nodes)
        if not expected or any(n != 1 for n in expected.values()) or seen.intersection(expected):
            raise ValueError("Shard selections must be nonempty and disjoint")
        seen.update(expected)
        shards.append(("\n".join(nodes) + "\n", expected))
    if not shards:
        raise ValueError("At least one shard file is required")
    return shards


def artifact_digest(path: Path) -> str:
    if path.is_symlink() or not path.is_file() or path.stat().st_nlink != 1:
        raise ValueError(f"{path.name} is missing or is not a private regular file")
    data = path.read_bytes()
    if not data:
        raise ValueError(f"{path.name} is empty")
    return sha256(data)


def pytest_artifacts(shard: Path, expected: Counter) -> dict[str, str]:
    junit = shard / "junit.xml"
    coverage = shard / ".coverage"
    hashes = {
        file.name: artifact_digest(file)
        for file in (shard / "selection.args", shard / "pytest.log", junit, coverage)
    }
    try:
        cases = ElementTree.fromstring(junit.read_bytes()).findall(".//testcase")
    except ElementTree.ParseError as error:
        raise ValueError("Invalid JUnit artifact") from error
    if (
        not cases
        or Counter((case.get("classname"), case.get("name")) for case in cases) != expected
        or any(child.tag in {"failure", "error", "skipped"} for case in cases for child in case)
    ):
        raise ValueError("JUnit does not prove that every selected case passed")
    try:
        with closing(sqlite3.connect(coverage.resolve().as_uri() + "?mode=ro", uri=True)) as db:
            meta = db.execute("SELECT value FROM meta WHERE key = 'has_arcs'").fetchone()
            populated = db.execute("SELECT 1 FROM arc LIMIT 1").fetchone()
    except sqlite3.Error as error:
        raise ValueError("Invalid coverage artifact") from error
    if meta != ("1",) or populated != (1,):
        raise ValueError("Missing branch coverage from this shard")
    return hashes


def run_shard(
    options: Options,
    root: Path,
    run_id: str,
    sha: str,
    image_id: str,
    index: int,
    selection: str,
    expected: Counter,
) -> dict:
    shard = root / f"shard-{index}"
    shard.mkdir(exist_ok=False)
    project = f"{options.project_prefix}-{run_id[:12]}-{index}"
    container = f"{project}-qualification"
    cmd = compose_command(options, project)
    selection_file = shard / "selection.args"
    selection_file.write_text(selection, encoding="utf-8", newline="\n")
    receipt = {
        "run_id": run_id,
        "sha": sha,
        "image_id": image_id,
        "shard": index,
        "project": project,
        "started_utc": now(),
        "selection_sha256": artifact_digest(selection_file),
        "start_exit_code": None,
        "stop_exit_code": None,
        "pytest_exit_code": None,
        "cleanup_exit_code": None,
        "outcome": "FAIL",
    }
    started = False
    try:
        image = requested_image(cmd, options.workspace, project)
        if image["Id"] != image_id:
            raise ValueError("Shard image differs from the verified run image")
        started = True
        receipt["start_exit_code"] = execute(
            [*cmd, "up", "-d", "--no-build", "--wait", "--wait-timeout", "80", "api-test"],
            options.workspace,
            shard / "start.log",
            options.timeout,
        )
        if receipt["start_exit_code"] != 0:
            raise ValueError("Compose launch failed")
        receipt["fixture_images"] = validate_running_fixture(
            cmd, options.workspace, project, image_id, sha
        )
        receipt["stop_exit_code"] = execute(
            [*cmd, "stop", "api-test"], options.workspace, shard / "stop-api.log", options.timeout
        )
        if receipt["stop_exit_code"] != 0:
            raise ValueError("Could not stop the API before executing this shard")
        receipt["pytest_exit_code"] = execute(
            [
                *cmd,
                "run",
                "--name",
                container,
                "--no-deps",
                "--pull",
                "never",
                "-T",
                "-v",
                f"{shard}:/results",
                "-v",
                f"{shard}:/artifacts",
                "-v",
                f"{selection_file}:/selection.args:ro",
                "-e",
                "COVERAGE_FILE=/results/.coverage",
                "backend-test",
                "python",
                "-u",
                "-m",
                "pytest",
                "-vv",
                "-W",
                "error",
                "-p",
                "no:cacheprovider",
                "--cov=orbitchat",
                "--cov-branch",
                "--cov-report=",
                "--junitxml=/results/junit.xml",
                "@/selection.args",
            ],
            options.workspace,
            shard / "pytest.log",
            options.timeout,
        )
        if receipt["pytest_exit_code"] != 0:
            raise ValueError("Pytest process failed")
        observed = inspect_pytest_container(container, options.workspace, project)
        if observed["Image"] != image_id:
            raise ValueError("Pytest container did not use the verified run image")
        receipt["container_id"] = observed["Id"]
        receipt["artifacts"] = pytest_artifacts(shard, expected)
        if receipt["selection_sha256"] != receipt["artifacts"]["selection.args"]:
            raise ValueError("Unexpected shard selection change")
        receipt["outcome"] = "PASS"
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        receipt["error"] = str(error)
    finally:
        if started:
            receipt["cleanup_exit_code"] = execute(
                [*cmd, "down", "--volumes", "--remove-orphans"],
                options.workspace,
                shard / "cleanup.log",
                options.timeout,
            )
            if receipt["cleanup_exit_code"] != 0:
                receipt["outcome"] = "FAIL"
                receipt["cleanup_failed"] = True
        receipt["finished_utc"] = now()
        write_json(shard / "receipt.json", receipt)
    return receipt


def verify_receipts(
    root: Path, run_id: str, sha: str, image_id: str, expected_shards: list[tuple[str, Counter]]
) -> bool:
    for index, (selection, expected) in enumerate(expected_shards, start=1):
        shard = root / f"shard-{index}"
        try:
            receipt = json.loads((shard / "receipt.json").read_text(encoding="utf-8"))
            if (
                receipt["run_id"] != run_id
                or receipt["sha"] != sha
                or receipt["image_id"] != image_id
                or receipt["shard"] != index
                or receipt["outcome"] != "PASS"
                or any(
                    receipt[key] != 0
                    for key in (
                        "start_exit_code",
                        "stop_exit_code",
                        "pytest_exit_code",
                        "cleanup_exit_code",
                    )
                )
                or receipt["selection_sha256"] != sha256(selection.encode())
                or receipt["artifacts"] != pytest_artifacts(shard, expected)
                or receipt["selection_sha256"] != receipt["artifacts"]["selection.args"]
            ):
                return False
        except (OSError, ValueError, KeyError, TypeError):
            return False
    return True


def combine(options: Options, root: Path, image_id: str) -> None:
    paths = [f"/results/shard-{i}/.coverage" for i in range(1, len(options.shard_files) + 1)]
    command = [
        "docker",
        "run",
        "--rm",
        "--pull",
        "never",
        "--network",
        "none",
        "-v",
        f"{root}:/results",
        "-e",
        "COVERAGE_FILE=/results/.coverage.combined",
        image_id,
        "python",
        "-m",
        "coverage",
    ]
    for action, args in (
        ("combine", ["--keep", *paths]),
        ("report", ["--fail-under=90"]),
        ("xml", ["-o", "/results/coverage.xml"]),
    ):
        if execute(
            [*command, action, *args],
            options.workspace,
            root / f"coverage-{action}.log",
            options.timeout,
        ):
            raise ValueError(f"Coverage {action} failed")
    artifact_digest(root / "coverage.xml")


def run(options: Options) -> int:
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,40}", options.project_prefix):
        raise ValueError("Use a short lower-case Compose project prefix")
    if options.timeout <= 0 or options.jobs < 1:
        raise ValueError("Shard timeout and jobs must be positive")
    run_id = uuid4().hex
    root = options.output_root / f"qualification-{run_id}"
    root.mkdir(parents=True, exist_ok=False)
    meta = {"run_id": run_id, "started_utc": now(), "outcome": "FAIL"}
    try:
        sha = git_revision(options.workspace)
        project = f"{options.project_prefix}-{run_id[:12]}-1"
        image = requested_image(compose_command(options, project), options.workspace, project)
        image_id = image["Id"]
        meta.update(sha=sha, image_id=image_id, repo_digests=image.get("RepoDigests") or [])
        if (image["Config"].get("Labels") or {}).get(REVISION_LABEL) != sha:
            raise ValueError(f"backend-test image label {REVISION_LABEL} must equal HEAD")
        hashes = {
            str(path): artifact_digest((options.workspace / path).resolve())
            for path in options.compose_files
        }
        meta["compose_files"] = hashes
        expected_shards = selections(options.shard_files)
        with ThreadPoolExecutor(max_workers=options.jobs) as pool:
            futures = [
                pool.submit(run_shard, options, root, run_id, sha, image_id, i, data, expected)
                for i, (data, expected) in enumerate(expected_shards, start=1)
            ]
            meta["shards"] = [future.result() for future in futures]
        if not verify_receipts(root, run_id, sha, image_id, expected_shards):
            raise ValueError("At least one shard failed or has unverified evidence")
        if git_revision(options.workspace) != sha or hashes != {
            str(path): artifact_digest((options.workspace / path).resolve())
            for path in options.compose_files
        }:
            raise ValueError("Checkout or Compose configuration changed during the run")
        combine(options, root, image_id)
        meta["outcome"] = "PASS"
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        meta["error"] = str(error)
        print(f"FAIL: {error}. Evidence in {root}")
        return 1
    finally:
        meta["finished_utc"] = now()
        write_json(root / "run.json", meta)
    print(f"PASS: {root}")
    return 0


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", type=Path, default=Path.cwd())
    parser.add_argument("--output-root", type=Path, required=True)
    parser.add_argument(
        "--compose-file", dest="compose_files", type=Path, action="append", required=True
    )
    parser.add_argument(
        "--shard-file", dest="shard_files", type=Path, action="append", required=True
    )
    parser.add_argument("--project-prefix", default="orbitchat-qualification")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--timeout", type=float, default=1200)
    args = parser.parse_args()
    args.workspace = args.workspace.resolve()
    args.output_root = args.output_root.resolve()
    try:
        status = run(Options(**vars(args)))
    except (ValueError, OSError) as error:
        parser.exit(2, f"{error}\n")
    raise SystemExit(status)


if __name__ == "__main__":
    main()
