"""Build and render Slint on a WSL GPU in an owned, headless Arch container.

Mounts only the project, Cargo caches and read-only GPU drivers. Does not mount
host X11/Wayland/PipeWire/audio sockets or open physical capture devices.
Mesa Dozen is experimental; the result reports that opt-in explicitly.
"""
import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess
import time

parser = argparse.ArgumentParser()
parser.add_argument("--image", default="orbitchat-slint-arch")
parser.add_argument("--vendor", choices=["amd", "intel", "any"], default="amd")
parser.add_argument("--keep", action="store_true", help="Keep the owned test environment running")
args = parser.parse_args()
root = Path(__file__).resolve().parents[3]
run_id = secrets.token_hex(5)
name = "orbitchat-wsl-gpu-" + run_id
out = root / "client/native/artifacts/wsl-gpu" / run_id
out.mkdir(parents=True, exist_ok=False)
container_out = "/workspace/" + out.relative_to(root).as_posix()
checks = []


def run(command, label):
    started = time.time()
    with (out / (label + ".log")).open("w", encoding="utf-8") as log:
        result = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=False)
    checks.append({"command": command, "exit_code": result.returncode,
                   "seconds": round(time.time() - started, 3), "log": label + ".log"})
    (out / "process.json").write_text(json.dumps({
        "source": "local-process", "platform": "Linux/Arch on WSL2",
        "container": name, "experimental_driver": "Mesa Dozen over D3D12",
        "host_display_or_media_access": False, "checks": checks,
    }, indent=2), encoding="utf-8")
    print(label, "PASS" if result.returncode == 0 else "FAIL", flush=True)
    if result.returncode:
        raise SystemExit(result.returncode)


created = False
try:
    command = ["docker", "run", "-d", "--name", name, "--init",
               "--label", "orbitchat.task=wsl-gpu-probe", "--device", "/dev/dxg",
               "--mount", f"type=bind,source={root},target=/workspace",
               "--mount", "type=bind,source=/usr/lib/wsl/lib,target=/usr/lib/wsl/lib,readonly",
               "--mount", "type=bind,source=/usr/lib/wsl/drivers,target=/usr/lib/wsl/drivers,readonly",
               "-w", "/workspace/client/native"]
    for kind, target in [("TARGET", "/build"), ("CARGO", "/cargo")]:
        volume = os.environ.get("ORBITCHAT_NATIVE_" + kind + "_VOLUME", "orbitchat-wsl-gpu-" + kind.lower())
        if not all(character.isalnum() or character in "-_" for character in volume):
            raise ValueError("Invalid test cache volume name")
        command += ["--mount", f"type=volume,source={volume},target={target}"]
    for value in ["CARGO_TARGET_DIR=/build", "CARGO_HOME=/cargo", "CARGO_BUILD_JOBS=2",
                  "CARGO_INCREMENTAL=0", "DISABLE_TELEMETRY=1", "CC=clang", "CXX=clang++",
                  "LD_LIBRARY_PATH=/usr/lib/wsl/lib", "VK_DRIVER_FILES=/usr/share/vulkan/icd.d/dzn_icd.json",
                  "XDG_RUNTIME_DIR=/tmp/orbitchat-gpu", "ORBITCHAT_GPU_PROBE_ALLOW_EXPERIMENTAL=1"]:
        command += ["-e", value]
    run(command + [args.image, "sleep", "infinity"], "container")
    created = True
    run(["docker", "exec", name, "pacman", "-S", "--noconfirm", "--needed", "vulkan-dzn", "vulkan-tools"], "driver")
    run(["docker", "exec", name, "mkdir", "-p", "/tmp/orbitchat-gpu"], "runtime")
    run(["docker", "exec", name, "vulkaninfo", "--summary"], "adapter")
    run(["docker", "exec", name, "cargo", "build", "--release", "--locked", "--bin", "orbitchat"], "build")
    run(["docker", "exec", name, "/build/release/orbitchat", "--gpu-probe", container_out + "/slint.png", args.vendor], "render")
finally:
    if created and not args.keep:
        subprocess.run(["docker", "rm", "-f", name], stdout=subprocess.DEVNULL, check=True)
    print("Evidence:", out, flush=True)
    if created and args.keep:
        print("Owned environment retained:", name, flush=True)
