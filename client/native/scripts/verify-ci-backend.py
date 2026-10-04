"""Own one disposable Compose fixture and one native acceptance container."""
import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess

root = Path(__file__).resolve().parents[3]
native = root / "client/native"
parser = argparse.ArgumentParser()
parser.add_argument("--image", default="orbitchat-slint-arch")
parser.add_argument("--profile", choices=["debug", "release"], default="release",
                    help="Use a prebuilt local profile; release remains the acceptance default")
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
    command = ["docker", "run", "--rm", "--init", "--name", container,
               "--network", "container:" + owner["project"] + "-api-1",
               "--mount", f"type=bind,source={root},target=/workspace",
               "--mount", target_mount,
               "-w", "/workspace/client/native", "-e", "CARGO_TARGET_DIR=/build",
               "-e", "DISABLE_TELEMETRY=1", args.image,
               "python", "scripts/verify-backend-linux.py", "--owner",
               "/workspace/" + owner_path.relative_to(root).as_posix(),
               "--binary", f"/build/{args.profile}/orbitchat"]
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
            subprocess.run(["docker", "stop", "--time", "15", *ids], check=True)
