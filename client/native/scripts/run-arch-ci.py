"""Canonical native Arch matrix on a disposable CI runner, without host devices."""
import os
from pathlib import Path
import secrets
import re
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
scratch = root / ".tmp/native-ci"
for directory in [scratch / "target", scratch / "cargo"]:
    directory.mkdir(parents=True, exist_ok=True)
container = "orbitchat-slint-arch-" + secrets.token_hex(5)
target_volume = os.environ.get("ORBITCHAT_NATIVE_TARGET_VOLUME")
cargo_volume = os.environ.get("ORBITCHAT_NATIVE_CARGO_VOLUME")
for volume in [target_volume, cargo_volume]:
    if volume and not re.fullmatch(r"orbitchat-rust-ci-[a-z0-9-]+", volume):
        raise ValueError("Only explicitly owned native CI volumes are supported")
target_mount = f"type=volume,source={target_volume},target=/build" if target_volume else f"type=bind,source={scratch / 'target'},target=/build"
cargo_mount = f"type=volume,source={cargo_volume},target=/cargo" if cargo_volume else f"type=bind,source={scratch / 'cargo'},target=/cargo"
command = ["docker", "run", "--name", container, "--init",
           "--mount", f"type=bind,source={root},target=/workspace",
           "--mount", target_mount,
           "--mount", cargo_mount,
           "-w", "/workspace/client/native", "-e", "CARGO_TARGET_DIR=/build",
           "-e", "CARGO_HOME=/cargo", "-e", "CARGO_BUILD_JOBS=4",
           "-e", "CARGO_INCREMENTAL=0", "-e", "CARGO_PROFILE_DEV_DEBUG=0",
           "-e", "CARGO_PROFILE_TEST_DEBUG=0", "-e", "CC=clang", "-e", "CXX=clang++"]
for name in ["ORBITCHAT_SOURCE_SHA", "GITHUB_SHA", "GITHUB_REPOSITORY", "GITHUB_WORKFLOW",
             "GITHUB_JOB", "GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_ACTIONS",
             "GITHUB_SERVER_URL"]:
    if name in os.environ: command += ["-e", name]
command += ["orbitchat-slint-arch", "bash", "scripts/verify-arch.sh"]
try:
    subprocess.run(command, cwd=root, check=True)
    subprocess.run([sys.executable, str(root / "client/native/scripts/verify-ci-backend.py")], cwd=root, check=True)
finally:
    # The randomized name is created only by this invocation; no shared stack.
    subprocess.run(["docker", "rm", "-f", container], stdout=subprocess.DEVNULL, check=True)
