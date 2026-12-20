"""Build a standalone V1 CodeQL Rust pack from a stock Linux 2.27.7 bundle.
Validate results and preserve a private recovery copy before the Actions upload.
"""
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
EXPECTED = "51a2bdb5a6a42ab4618683521ad2de7e191fdb225b45131b5dc87b37631a4a0b"
PATCHED = "54539d7c9614f26589011c6f226bffa606e0e12cd808291e5d6d9d402b3ee1c1"
TYPES = Path(".codeql/libraries/codeql/typeinference/0.0.44")
LIBRARY = TYPES / "codeql/typeinference/internal/TypeInference.qll"
SUITE = Path("codeql-suites/rust-code-scanning.qls")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(cli_root, output):
    cli_root = cli_root.resolve(strict=True)
    pack = cli_root / "qlpacks/codeql/rust-queries/0.1.48"
    cli = cli_root / "codeql"
    output = output.resolve()
    if output.is_relative_to(cli_root) or output.exists():
        raise ValueError("Choose a new lab directory outside the CodeQL installation")
    if digest(pack / LIBRARY) != EXPECTED:
        raise ValueError("Unrecognized original library, refusing to patch")
    output.mkdir(mode=0o700, parents=True)
    dest = output / "rust"
    shutil.copytree(pack, dest, ignore=shutil.ignore_patterns("*.qlx", "precompiled"))
    subprocess.run(["git", "apply", "--whitespace=error", "-p3",
                    str(HERE / "type-inference.patch")], cwd=dest / TYPES, check=True)
    if digest(dest / LIBRARY) != PATCHED or digest(pack / LIBRARY) != EXPECTED:
        raise ValueError("Unexpected patch result or modified source bundle")

    def selection(root):
        data = subprocess.check_output([cli, "resolve", "queries", root / SUITE], text=True)
        return sorted(Path(p).relative_to(root).as_posix() for p in data.splitlines() if p.strip())

    names = selection(pack)
    if len(names) != 38 or names != selection(dest):
        raise ValueError("Query selection differs")
    for name in names:
        if digest(dest / name) != digest(pack / name):
            raise ValueError("Changed query " + name)
    (output / "queries.txt").write_text("\n".join(names) + "\n")
    print("Verified 38 original query sources and the changed inference library")
    print("Patched library SHA256", PATCHED)


def private_dir(name):
    root = Path(os.environ["RUNNER_TOOL_CACHE"])
    folder = root / name
    if not root.is_absolute() or root.resolve(strict=True) != root:
        raise ValueError("Unexpected runner tool cache")
    folder.mkdir(mode=0o700, exist_ok=True)
    info = folder.lstat()
    if (not stat.S_ISDIR(info.st_mode) or info.st_uid != os.geteuid()
            or stat.S_IMODE(info.st_mode) != 0o700):
        raise ValueError("Unsafe runner directory")
    return folder


def recovery_dir():
    return private_dir("flint-rust-sarif")


def cargo_cache():
    folder = private_dir("flint-rust-cargo-v1")
    # Keep only completed Cargo build products here. This cache is unrelated
    # to the private SARIF archive, the CodeQL database and compiled QL plans.
    size = int(subprocess.check_output(["du", "-s", "-B1", "--", folder]).split()[0])
    print(f"Rust Cargo target cache: {size} bytes")
    if size > 15 * 1024**3:
        if not shutil.rmtree.avoids_symlink_attacks:
            raise ValueError("Unsafe recursive cleanup on this platform")
        shutil.rmtree(folder)
        print("Discarded oversized Rust Cargo target cache")
        folder = private_dir("flint-rust-cargo-v1")
    return folder


def scoped_sources(tracked, scope):
    if scope == "full":
        return tracked
    if scope != "weekly":
        raise ValueError("Unknown Rust scope")
    # The generated config lists literal test/example paths only. Never
    # interpret glob patterns as permission to omit production files.
    lines = (HERE / "rust-weekly.yml").read_text().split("paths-ignore:\n")[1].splitlines()
    exclusions = set()
    for line in lines:
        if not re.fullmatch(r"  - screenshare/(?:android/(?:preview/)?tests|tests|examples)/[\w-]+\.rs", line):
            raise ValueError("Unexpected weekly exclusion")
        exclusions.add(line[4:])
    if len(exclusions) != 18 or not exclusions <= tracked:
        raise ValueError("Review weekly exclusions against tracked files")
    return tracked - exclusions


def save_report(report, expected_digest):
    run_id = os.environ["GITHUB_RUN_ID"]
    attempt = os.environ["GITHUB_RUN_ATTEMPT"]
    sha = os.environ["GITHUB_SHA"]
    if (not all(re.fullmatch(r"[1-9][0-9]*", v) for v in (run_id, attempt))
            or not re.fullmatch(r"[a-f0-9]{40}", sha)):
        raise ValueError("Invalid run identity")
    dest = recovery_dir() / f"{run_id}-{attempt}-{sha}.sarif"
    # Stage on the same filesystem and publish without replacing an earlier copy.
    with tempfile.NamedTemporaryFile(dir=dest.parent) as staged:
        with report.open("rb") as source:
            shutil.copyfileobj(source, staged)
        staged.flush()
        os.fsync(staged.fileno())
        if digest(Path(staged.name)) != expected_digest:
            raise ValueError("SARIF copy differs from validated report")
        os.link(staged.name, dest)
    return dest


def verify(output):
    db = output / "db"
    expected = (output / "queries.txt").read_text().splitlines()
    result_dir = db / "results/codeql/rust-queries"
    actual = {f.relative_to(result_dir).with_suffix(".ql").as_posix()
              for f in result_dir.rglob("*.bqrs") if f.stat().st_size}
    if len(actual) != 38 or set(expected) != actual:
        raise ValueError("Incomplete or unexpected query results")

    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", "*.rs"])
    sources = set(tracked.decode().rstrip("\0").split("\0")) - {""}
    scope = os.environ["RUST_SCOPE"]
    sources = scoped_sources(sources, scope)
    baseline = json.loads((db / "baseline-info.json").read_text())
    if not sources or sources - set(baseline["languages"]["rust"]["files"]):
        raise ValueError("Missing tracked Rust files in source inventory")
    sarif = output / "trial.sarif"
    if not stat.S_ISREG(sarif.lstat().st_mode):
        raise ValueError("Expected a regular SARIF file")
    data = sarif.read_bytes()
    checksum = hashlib.sha256(data).hexdigest()
    run, = json.loads(data)["runs"]
    if not run.get("invocations") or not all(i.get("executionSuccessful") for i in run["invocations"]):
        raise ValueError("Unsuccessful SARIF invocation")
    if not run["tool"]["driver"]["rules"] or digest(output / "rust" / LIBRARY) != PATCHED:
        raise ValueError("Unexpected pack or empty SARIF rules")
    # Confirm that evaluation used the factored relation, not the stock plan.
    relation = re.compile(
        r"Created relation TypeInference::AssocFunctionResolution::SelfArgIsInstantiationOf::"
        r"ArgSubstIsInstantiationOf::getNthTypeAt/3#[a-z0-9]+/4@\S+ with (\d+) rows"
    )
    counts = []
    for path in (db / "log").glob("execute-queries-*.log"):
        with path.open(encoding="utf-8", errors="replace") as log:
            for line in log:
                match = relation.search(line)
                if match:
                    counts.append(int(match[1]))
    if not counts:
        raise ValueError("Unable to confirm the optimized query plan")
    if not isinstance(run.get("results"), list):
        raise ValueError("Missing or invalid SARIF results")
    result_count = len(run["results"])
    saved = save_report(sarif, checksum)
    # Summarize extraction health without exposing individual findings in public logs.
    for metric in run.get("properties", {}).get("metricResults", []):
        key = metric.get("ruleId", "")
        if re.fullmatch(r"rust/[a-z/-]*(?:successfully-extracted-files|files-extracted-with-errors)", key):
            print(key, int(metric["value"]))
    for kind in ("extraction-errors", "extraction-warnings", "unresolved-macro-calls"):
        count = sum(
            notification.get("descriptor", {}).get("id") == "rust/diagnostics/" + kind
            for invocation in run["invocations"]
            for notification in invocation.get("toolExecutionNotifications", [])
        )
        print(f"Rust diagnostics {kind}: {count}")
    print(f"Verified private SARIF copy: {saved.name}, SHA256 {checksum}")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        print(f"### Rust CodeQL V1 ({scope})", file=summary)
        print(f"Tracked Rust files in baseline: {len(sources)}. Completed queries: {len(actual)}.", file=summary)
        print(f"Largest observed getNthTypeAt/3 relation: {max(counts)} rows.", file=summary)
        print(f"Local SARIF results: {result_count}. See the upload step for processing status.", file=summary)
        print(f"Private runner copy: {saved.name}. SARIF SHA256: {checksum}", file=summary)


if __name__ == "__main__":
    folder = Path(os.environ["RUNNER_TEMP"]) / "rust-inference"
    if sys.argv[1:] == ["prepare"]:
        recovery_dir()
        cache = cargo_cache()
        with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8") as env:
            print(f"RUST_CARGO_CACHE={cache}", file=env)
        prepare(Path(os.environ["CLI_ROOT"]), folder)
    elif sys.argv[1:] == ["finish-cache"]:
        cargo_cache()
    elif sys.argv[1:] == ["verify"]:
        verify(folder)
    else:
        raise SystemExit("Expected prepare, finish-cache or verify")
