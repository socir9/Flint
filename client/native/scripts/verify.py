"""Run the actual Rust/Slint verification matrix; fail on every nonzero exit."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

parser = argparse.ArgumentParser()
parser.add_argument("--output", default="artifacts/verification.json")
parser.add_argument("--feature-matrix", action="store_true", help="Also lint non-shipped optional feature configurations")
parser.add_argument("--private-runtime", action="store_true", help="Verify a configured private runtime; actual signed-update acceptance is a separate release gate")
parser.add_argument("--public-trust", type=Path, help="Reviewed public policy compiled into the private runtime")
args = parser.parse_args()
if args.private_runtime and not args.public_trust:
    parser.error("--private-runtime requires --public-trust")
root = Path(__file__).resolve().parents[1]
os.chdir(root)
os.environ["DISABLE_TELEMETRY"] = "1"
binary = root / "target/release" / ("orbitchat.exe" if sys.platform == "win32" else "orbitchat")
if os.environ.get("CARGO_TARGET_DIR"):
    binary = Path(os.environ["CARGO_TARGET_DIR"]) / "release" / binary.name
commands = [
    ["cargo", "fmt", "--all", "--", "--check"],
    [sys.executable, "scripts/run-rust-tests.py"],
    ["cargo", "clippy", "--workspace", "--all-targets", "--all-features", "--locked", "--", "-D", "warnings"],
    ["node", "--test", "tests/theme-contract.test.mjs", "tests/workflow-contract.test.mjs",
     "scripts/windows-signing-contract.test.mjs", "../scripts/windows-services.test.mjs",
     "../../.github/scripts/test-evidence.test.mjs", "../../.github/scripts/verify-machine-evidence.test.mjs"],
    [sys.executable, "scripts/run-tooling-tests.py"],
    [sys.executable, "../../scripts/tests/test_test_all.py"],
    ["python", "../scripts/sanitize-artifacts.test.py"],
    ["cargo", "build", "--workspace", "--release", "--locked"],
    [str(binary), "--verify-ui"],
    [str(binary), "--verify-ux"],
    [str(binary), "--verify-ptt"],
    [str(binary), "--verify-fonts"],
    [str(binary), "--verify-tray"],
    [str(binary), "--verify-notifications"],
    [str(binary), "--verify-updater"],
    [str(binary), "--build-info"],
    [str(binary), "--verify-media"],
]
if sys.platform == "win32":
    commands.insert(commands.index([str(binary), "--verify-ui"]), [
        "python", "scripts/verify-windows-subsystem.py", str(binary),
        str(binary.with_name("orbitchat-update.exe")),
    ])
if args.feature_matrix:
    commands[3:3] = [
        ["cargo", "clippy", "--workspace", "--all-targets", "--no-default-features", "--locked", "--", "-D", "warnings"],
        ["cargo", "clippy", "--workspace", "--all-targets", "--no-default-features", "--features", "desktop", "--locked", "--", "-D", "warnings"],
    ]
if args.private_runtime:
    commands[commands.index([str(binary), "--verify-updater"])] = [
        sys.executable, "scripts/verify-private-updater-guard.py", str(binary),
        "--public-trust", str(args.public_trust.resolve()),
    ]
entries = []
report = Path(args.output)
report.parent.mkdir(parents=True, exist_ok=True)
for command in commands:
    print("RUN:", " ".join(command), flush=True)
    started = time.monotonic()
    result = subprocess.run(command, check=False)
    entries.append({"command": command, "exit_code": result.returncode, "seconds": round(time.monotonic()-started, 3)})
    report.write_text(json.dumps({"source":"local-process", "platform":sys.platform, "checks":entries}, indent=2), encoding="utf-8")
    if result.returncode:
        sys.exit(result.returncode)
print("All verification commands exited 0.", flush=True)
