"""Build a standalone experimental CodeQL Rust pack from a stock Linux 2.27.7 bundle.
Prepare in runner temp and validate local results. No uploads.
"""
import json
import os
import re
import sys
import hashlib
import shutil
import subprocess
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
    baseline = json.loads((db / "baseline-info.json").read_text())
    if not sources or sources - set(baseline["languages"]["rust"]["files"]):
        raise ValueError("Missing tracked Rust files in source inventory")
    sarif = output / "trial.sarif"
    run, = json.loads(sarif.read_bytes())["runs"]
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
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        print("### Experimental Rust inference run", file=summary)
        print(f"Tracked Rust files in baseline: {len(sources)}. Completed queries: {len(actual)}.", file=summary)
        print(f"Largest observed getNthTypeAt/3 relation: {max(counts)} rows.", file=summary)
        print(f"Local SARIF results: {len(run['results'])}. No upload to Code Scanning.", file=summary)
        print(f"SARIF SHA256: {digest(sarif)}", file=summary)


if __name__ == "__main__":
    folder = Path(os.environ["RUNNER_TEMP"]) / "rust-inference"
    if sys.argv[1:] == ["prepare"]:
        prepare(Path(os.environ["CLI_ROOT"]), folder)
    elif sys.argv[1:] == ["verify"]:
        verify(folder)
    else:
        raise SystemExit("Expected prepare or verify")
