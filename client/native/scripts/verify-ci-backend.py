"""Own one disposable Compose fixture and one native acceptance container."""
import argparse
import json
import os
from pathlib import Path
import secrets
import re
import subprocess
from fixture_networks import release_empty_networks

root = Path(__file__).resolve().parents[3]
native = root / "client/native"
parser = argparse.ArgumentParser()
parser.add_argument("--image", default="orbitchat-slint-arch")
parser.add_argument("--profile", choices=["debug", "release"], default="release",
                    help="Use a prebuilt local profile; release remains the acceptance default")
parser.add_argument("--benchmark-output", help="New native/artifacts path relative to native for local measurements")
parser.add_argument("--benchmark-seconds", type=int, default=10)
parser.add_argument("--benchmark-repetitions", type=int, default=3)
parser.add_argument("--network-subnet", default=os.environ.get("ORBITCHAT_NATIVE_FIXTURE_SUBNET"),
                    help="Explicit checked unused private subnet; never prune other fixtures")
args = parser.parse_args()
output = native / "artifacts/backend-ci" / secrets.token_hex(5)
owner_path = output / "owner.json"
target = Path(os.environ.get("ORBITCHAT_NATIVE_TARGET", root / ".tmp/native-ci/target")).resolve()
target_volume = os.environ.get("ORBITCHAT_NATIVE_TARGET_VOLUME")
target_mount = f"type=volume,source={target_volume},target=/build" if target_volume else f"type=bind,source={target},target=/build"
cargo_volume = os.environ.get("ORBITCHAT_NATIVE_CARGO_VOLUME")
if cargo_volume and not re.fullmatch(r"orbitchat-rust-ci-[a-z0-9-]+", cargo_volume):
    raise ValueError("Only explicitly owned Cargo cache volumes are supported")
cargo_directory = root / ".tmp/native-ci/cargo"
cargo_directory.mkdir(parents=True, exist_ok=True)
cargo_mount = f"type=volume,source={cargo_volume},target=/cargo" if cargo_volume else f"type=bind,source={cargo_directory},target=/cargo"
container = "orbitchat-rust-acceptance-" + output.name
try:
    start_command = ["python", str(native / "scripts/start-test-backend.py"),
                     "--output", str(output), "--rtc-internal", "--wait"]
    if args.network_subnet:
        start_command += ["--network-subnet", args.network_subnet]
    subprocess.run(start_command, check=True)
    owner = json.loads(owner_path.read_text())
    if not re.fullmatch(r"orbitchat-rust-[a-f0-9]+", owner["project"]):
        raise ValueError("Expected the newly owned native fixture")
    api_ids = subprocess.check_output(["docker", "ps", "-q", "--filter", "label=com.docker.compose.project=" + owner["project"],
                                       "--filter", "label=com.docker.compose.service=api"], text=True).split()
    if len(api_ids) != 1:
        raise ValueError("Expected one owned API service")
    inspected = json.loads(subprocess.check_output(["docker", "inspect", api_ids[0]], text=True))[0]
    fixture_env = dict(value.split("=", 1) for value in inspected["Config"]["Env"] if "=" in value)
    # Secrets are passed by environment name, never argv, logs or owner files.
    acceptance_env = os.environ.copy()
    acceptance_env.update(LIVEKIT_API_KEY=fixture_env["ORBITCHAT_LIVEKIT_API_KEY"],
                          LIVEKIT_API_SECRET=fixture_env["ORBITCHAT_LIVEKIT_API_SECRET"],
                          ORBITCHAT_MEDIA_FIXTURE_OWNER=owner["project"])
    source_head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    command = ["docker", "run", "--rm", "--init", "--name", container,
               "--network", "container:" + owner["project"] + "-api-1",
               "--mount", f"type=bind,source={root},target=/workspace",
               "--mount", target_mount,
               "--mount", cargo_mount,
               "-w", "/workspace/client/native", "-e", "CARGO_TARGET_DIR=/build",
               "-e", "CARGO_HOME=/cargo", "-e", "CARGO_BUILD_JOBS=2",
               "-e", "CARGO_INCREMENTAL=0", "-e", "CARGO_PROFILE_DEV_DEBUG=0", "-e", "CARGO_PROFILE_TEST_DEBUG=0",
               "-e", "CC=clang", "-e", "CXX=clang++",
               "-e", "LIVEKIT_API_KEY", "-e", "LIVEKIT_API_SECRET", "-e", "ORBITCHAT_MEDIA_FIXTURE_OWNER",
               "-e", "ORBITCHAT_SOURCE_SHA=" + source_head,
               "-e", "DISABLE_TELEMETRY=1", args.image,
               "python", "scripts/verify-backend-linux.py", "--owner",
               "/workspace/" + owner_path.relative_to(root).as_posix(),
               "--binary", f"/build/{args.profile}/orbitchat"]
    if args.benchmark_output:
        command += ["--benchmark-output", args.benchmark_output, "--benchmark-seconds", str(args.benchmark_seconds),
                    "--benchmark-repetitions", str(args.benchmark_repetitions)]
        if args.profile == "debug": command += ["--allow-debug"]
    subprocess.run(command, env=acceptance_env, check=True)
finally:
    # Stop only fixture-labelled containers created by this invocation; retain
    # volumes and local historical reports. Never target the development stack.
    if owner_path.exists():
        owner = json.loads(owner_path.read_text())
        assert owner["project"].startswith("orbitchat-rust-")
        ids = subprocess.check_output(["docker", "ps", "-aq", "--filter",
                                       "label=com.docker.compose.project=" + owner["project"]], text=True).split()
        if ids:
            subprocess.run(["docker", "stop", "--timeout", "15", *ids], check=True)
        release_empty_networks(owner["project"])
