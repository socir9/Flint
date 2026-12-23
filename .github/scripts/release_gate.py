#!/usr/bin/env python3
"""Fail-closed release gate for trusted Flint main commits.

The gate never trusts a PR checkout for release logic.  It runs from the
default branch workflow, resolves the merged PR for the main commit, verifies
the author and source repository, and then checks the successful CI runs for
the PR head SHA.  Platform outputs are derived from the first-parent diff of
the main commit so a release cannot accidentally package an unrelated area.
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from typing import Any, Iterable
from urllib.error import HTTPError, URLError
from urllib.parse import quote
from urllib.request import Request, urlopen


REPOSITORY = "socir9/Flint"
ALLOWED_AUTHORS = {"socir9", "Blendehr"}
WORKFLOWS = {
    "screenshare": "ScreenShare",
    "android": "Android",
    "backend": "Backend",
    "integration": "Integration",
    "codeql": "CodeQL – Actions, C++, Python, JVM",
    "evidence": "Test evidence structure",
}


class GateError(RuntimeError):
    pass


def _normalise(paths: Iterable[str]) -> list[str]:
    return [path.replace("\\", "/").removeprefix("./") for path in paths if path]


def classify_paths(paths: Iterable[str]) -> dict[str, Any]:
    """Return the release and CI scope for a set of changed repository paths."""

    paths = _normalise(paths)
    screenshare_ci = any(path.startswith("screenshare/") for path in paths)
    desktop = any(
        path.startswith("screenshare/") and not path.startswith("screenshare/android/")
        for path in paths
    )
    android = any(
        path.startswith(("screenshare/android/", "screenshare/ui/", "screenshare/src/"))
        for path in paths
    )
    backend = any(
        path.startswith(("server/", "contracts/", "infra/"))
        or path.startswith("compose")
        for path in paths
    )
    code = desktop or android or backend or any(
        path.startswith((".github/codeql/", "gradle/"))
        or path in {".github/workflows/codeql.yml", "gradle.properties"}
        or path.endswith(".gradle")
        for path in paths
    )
    evidence = bool(paths) and any(
        path.startswith((".github/", "screenshare/", "server/", "contracts/", "infra/"))
        or path.startswith("compose")
        for path in paths
    )
    # A release is meaningful only when a shipped client changed.  CI-only
    # changes still receive their own checks but do not create an artifact.
    release = desktop or android
    return {
        "release": release,
        "screenshare_ci": screenshare_ci,
        "windows": desktop,
        "linux": desktop,
        "android": android,
        "backend": backend,
        "codeql": code,
        "evidence": evidence,
        "paths": paths,
    }


def required_workflows(scope: dict[str, Any]) -> list[str]:
    required: list[str] = []
    if scope["screenshare_ci"]:
        required.append(WORKFLOWS["screenshare"])
    if scope["android"]:
        required.append(WORKFLOWS["android"])
    if scope["backend"]:
        required.extend((WORKFLOWS["backend"], WORKFLOWS["integration"]))
    if scope["codeql"]:
        required.append(WORKFLOWS["codeql"])
    if scope["evidence"]:
        required.append(WORKFLOWS["evidence"])
    return list(dict.fromkeys(required))


def _git(repo: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", *args], cwd=repo, check=True, capture_output=True, text=True
    )
    return result.stdout.strip()


def changed_files(repo: Path, sha: str) -> list[str]:
    parents = _git(repo, "show", "-s", "--format=%P", sha).split()
    if not parents:
        return _normalise(_git(repo, "ls-tree", "-r", "--name-only", sha).splitlines())
    # A merge commit's first parent is the protected main history.  A normal
    # commit uses its only parent.  This makes the scope exactly the delivered
    # change and avoids packaging files from earlier main commits.
    return _normalise(
        _git(repo, "diff", "--no-renames", "--name-only", "-z", parents[0], sha).split("\0")
    )


def _api(path: str, token: str) -> Any:
    request = Request(
        "https://api.github.com" + path,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "flint-release-gate",
        },
    )
    try:
        with urlopen(request, timeout=30) as response:
            return json.load(response)
    except (HTTPError, URLError) as error:
        raise GateError(f"GitHub API request failed for {path}: {error}") from error


def _merged_pr(repository: str, sha: str, token: str) -> dict[str, Any]:
    pulls = _api(
        f"/repos/{repository}/commits/{quote(sha)}/pulls", token
    )
    matches: list[dict[str, Any]] = []
    for pull in pulls:
        number = pull.get("number")
        if not isinstance(number, int):
            continue
        full = _api(f"/repos/{repository}/pulls/{number}", token)
        head_repo = (full.get("head") or {}).get("repo") or {}
        if (
            full.get("merged_at")
            and full.get("merge_commit_sha") == sha
            and (full.get("base") or {}).get("ref") == "main"
            and (full.get("user") or {}).get("login") in ALLOWED_AUTHORS
            and head_repo.get("full_name") == repository
        ):
            matches.append(full)
    if len(matches) != 1:
        raise GateError(
            f"Expected exactly one merged main PR from {sorted(ALLOWED_AUTHORS)}, "
            f"found {len(matches)} for {sha}"
        )
    return matches[0]


def _successful_runs(repository: str, sha: str, token: str) -> list[dict[str, Any]]:
    data = _api(
        f"/repos/{repository}/actions/runs?head_sha={quote(sha)}&per_page=100", token
    )
    runs = data["workflow_runs"]
    if data["total_count"] != len(runs):
        raise GateError("Incomplete Actions run list")
    return [run for run in runs if run["head_sha"] == sha and run["event"] == "pull_request"
            and run["head_repository"]["full_name"] == repository
            and run["repository"]["full_name"] == repository
            and run["path"] in {f".github/workflows/{key if key != 'evidence' else 'test-evidence'}.yml"
                                for key, name in WORKFLOWS.items() if name == run["name"]}]


def _check_runs(runs: list[dict[str, Any]], required: list[str]) -> dict[str, str]:
    result: dict[str, str] = {}
    for workflow in required:
        candidates = [run for run in runs if run.get("name") == workflow]
        if candidates:
            latest = max(candidates, key=lambda run: (run.get("id", 0), run.get("run_attempt", 0)))
            if latest.get("status") == "completed" and latest.get("conclusion") == "success":
                result[workflow] = "success"
            else:
                result[workflow] = f"{latest.get('status')}/{latest.get('conclusion')}"
        else:
            result[workflow] = "missing"
    return result


def verify(
    repo: Path,
    repository: str,
    release_sha: str,
    ref: str,
    token: str,
    wait_seconds: int = 0,
    interval_seconds: int = 20,
) -> dict[str, Any]:
    if repository != REPOSITORY:
        raise GateError("Release is allowed only for socir9/Flint")
    if ref != "refs/heads/main":
        raise GateError("Release is allowed only from refs/heads/main")
    if len(release_sha) != 40 or any(char not in "0123456789abcdef" for char in release_sha):
        raise GateError("Release SHA must be a full lowercase commit SHA")

    if _git(repo, "rev-parse", "HEAD") != release_sha or _git(repo, "rev-parse", "origin/main") != release_sha:
        raise GateError("Target must be the current checked-out origin/main")
    scope = classify_paths(changed_files(repo, release_sha))
    pull = _merged_pr(repository, release_sha, token)
    source_sha = ((pull.get("head") or {}).get("sha") or "").lower()
    if len(source_sha) != 40 or any(char not in "0123456789abcdef" for char in source_sha):
        raise GateError("Merged PR head SHA is invalid")
    required = required_workflows(scope)
    deadline = time.monotonic() + max(0, wait_seconds)
    while True:
        runs = _successful_runs(repository, source_sha, token)
        states = _check_runs([r for r in runs if r["head_branch"] == pull["head"]["ref"]
                              and (not r["pull_requests"] or any(pr["number"] == pull["number"]
                                   for pr in r["pull_requests"]))], required)
        pending = {name: state for name, state in states.items() if state != "success"}
        if not pending:
            break
        if time.monotonic() >= deadline:
            raise GateError(
                "Required checks are not green for the merged PR head "
                f"{source_sha}: {json.dumps(pending, sort_keys=True)}"
            )
        time.sleep(min(interval_seconds, max(1, int(deadline - time.monotonic()))))

    return {
        "ready": True,
        "release_sha": release_sha,
        "source_sha": source_sha,
        "pr": pull["number"],
        "author": (pull.get("user") or {}).get("login"),
        "required": required,
        "checks": {name: "success" for name in required},
        **{key: scope[key] for key in ("release", "windows", "linux", "android", "backend")},
        "paths": scope["paths"],
    }


def _write_outputs(result: dict[str, Any], output: str | None) -> None:
    if not output:
        return
    with open(output, "a", encoding="utf-8") as stream:
        for key, value in result.items():
            if isinstance(value, (dict, list)):
                value = json.dumps(value, separators=(",", ":"))
            stream.write(f"{key}={str(value).lower() if isinstance(value, bool) else value}\n")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    scope_parser = sub.add_parser("scope")
    scope_parser.add_argument("--repo", type=Path, required=True)
    scope_parser.add_argument("--sha", required=True)
    verify_parser = sub.add_parser("verify")
    verify_parser.add_argument("--repo", type=Path, required=True)
    verify_parser.add_argument("--repository", default=os.environ.get("GITHUB_REPOSITORY", ""))
    verify_parser.add_argument("--sha", required=True)
    verify_parser.add_argument("--ref", default=os.environ.get("GITHUB_REF", ""))
    verify_parser.add_argument("--token", default=os.environ.get("GITHUB_TOKEN", ""))
    verify_parser.add_argument("--wait-seconds", type=int, default=0)
    verify_parser.add_argument("--output")
    args = parser.parse_args(argv)
    if args.command == "scope":
        print(json.dumps(classify_paths(changed_files(args.repo, args.sha)), sort_keys=True))
        return 0
    if not args.token:
        raise GateError("GITHUB_TOKEN is required for release verification")
    result = verify(
        args.repo,
        args.repository,
        args.sha,
        args.ref,
        args.token,
        wait_seconds=args.wait_seconds,
    )
    print(json.dumps(result, sort_keys=True))
    _write_outputs(result, args.output)
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (GateError, subprocess.CalledProcessError) as error:
        print(f"::error::{error}", file=sys.stderr)
        raise SystemExit(1)
