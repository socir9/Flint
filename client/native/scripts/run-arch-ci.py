"""Canonical native Arch matrix on a disposable CI runner, without host devices."""
import os
from pathlib import Path
import secrets
import re
import stat
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
scratch = root / ".tmp/native-ci"
for directory in [scratch / "target", scratch / "cargo"]:
    directory.mkdir(parents=True, exist_ok=True)
container = "orbitchat-slint-arch-" + secrets.token_hex(5)
image = os.environ.get("ORBITCHAT_NATIVE_ARCH_IMAGE", "orbitchat-slint-arch")
source_sha = os.environ.get("ORBITCHAT_SOURCE_SHA") or subprocess.check_output(
    ["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
if not re.fullmatch(r"[0-9a-f]{40}", source_sha):
    raise ValueError("Native source SHA must be the actual selected commit")
node_directory = root / "client/node_modules"
try:
    node_metadata = node_directory.lstat()
except FileNotFoundError:
    node_metadata = None
if node_directory.is_symlink() or (node_metadata is not None and
        getattr(node_metadata, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400)):
    raise ValueError("Private Docker node_modules mount refuses host links/junctions; preserve that cache and use an isolated workspace")
target_volume = os.environ.get("ORBITCHAT_NATIVE_TARGET_VOLUME")
cargo_volume = os.environ.get("ORBITCHAT_NATIVE_CARGO_VOLUME")
node_volume = os.environ.get("ORBITCHAT_NATIVE_NODE_VOLUME", "orbitchat-rust-ci-node-" + secrets.token_hex(5))
for volume in [target_volume, cargo_volume, node_volume]:
    if volume and not re.fullmatch(r"orbitchat-rust-ci-[a-z0-9-]+", volume):
        raise ValueError("Only explicitly owned native CI volumes are supported")
target_mount = f"type=volume,source={target_volume},target=/build" if target_volume else f"type=bind,source={scratch / 'target'},target=/build"
cargo_mount = f"type=volume,source={cargo_volume},target=/cargo" if cargo_volume else f"type=bind,source={scratch / 'cargo'},target=/cargo"
command = ["docker", "run", "--name", container, "--init",
           "--mount", f"type=bind,source={root},target=/workspace",
           "--mount", target_mount,
           "--mount", cargo_mount,
           "--mount", f"type=volume,source={node_volume},target=/workspace/client/node_modules,volume-nocopy",
           "-w", "/workspace/client/native", "-e", "CARGO_TARGET_DIR=/build",
           "-e", "CARGO_HOME=/cargo", "-e", "CARGO_BUILD_JOBS=2",
           "-e", "CARGO_INCREMENTAL=0", "-e", "CARGO_PROFILE_DEV_DEBUG=0",
           "-e", "CARGO_PROFILE_TEST_DEBUG=0", "-e", "CC=clang", "-e", "CXX=clang++"]
command += ["-e", "ORBITCHAT_SOURCE_SHA=" + source_sha]
for name in ["GITHUB_SHA", "GITHUB_REPOSITORY", "GITHUB_WORKFLOW",
             "GITHUB_JOB", "GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_ACTIONS",
             "GITHUB_SERVER_URL"]:
    if name in os.environ: command += ["-e", name]
command += [image, "bash", "scripts/verify-arch.sh"]
try:
    subprocess.run(command, cwd=root, check=True)
    subprocess.run([sys.executable, str(root / "client/native/scripts/verify-ci-backend.py"), "--image", image], cwd=root, check=True)
finally:
    # The randomized name is created only by this invocation; no shared stack.
    subprocess.run(["docker", "rm", "-f", container], stdout=subprocess.DEVNULL, check=True)
