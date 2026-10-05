"""Own one disposable Compose fixture and one native acceptance container."""
import argparse
import json
import os
from pathlib import Path
import secrets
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
args = parser.parse_args()
output = native / "artifacts/backend-ci" / secrets.token_hex(5)
owner_path = output / "owner.json"
target = Path(os.environ.get("ORBITCHAT_NATIVE_TARGET", root / ".tmp/native-ci/target")).resolve()
target_volume = os.environ.get("ORBITCHAT_NATIVE_TARGET_VOLUME")
target_mount = f"type=volume,source={target_volume},target=/build" if target_volume else f"type=bind,source={target},target=/build"
container = "orbitchat-rust-acceptance-" + output.name
try:
    subprocess.run(["python", str(native / "scripts/start-test-backend.py"),
                    "--output", str(output), "--rtc-internal", "--wait"], check=True)
    owner = json.loads(owner_path.read_text())
    source_head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    command = ["docker", "run", "--rm", "--init", "--name", container,
               "--network", "container:" + owner["project"] + "-api-1",
               "--mount", f"type=bind,source={root},target=/workspace",
               "--mount", target_mount,
               "-w", "/workspace/client/native", "-e", "CARGO_TARGET_DIR=/build",
               "-e", "ORBITCHAT_SOURCE_SHA=" + source_head,
               "-e", "DISABLE_TELEMETRY=1", args.image,
               "python", "scripts/verify-backend-linux.py", "--owner",
               "/workspace/" + owner_path.relative_to(root).as_posix(),
               "--binary", f"/build/{args.profile}/orbitchat"]
    if args.benchmark_output:
        command += ["--benchmark-output", args.benchmark_output, "--benchmark-seconds", str(args.benchmark_seconds),
                    "--benchmark-repetitions", str(args.benchmark_repetitions)]
        if args.profile == "debug": command += ["--allow-debug"]
    subprocess.run(command, check=True)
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
