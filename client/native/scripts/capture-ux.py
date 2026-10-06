"""Capture actual Slint views into a fresh evidence directory; never update goldens."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

native = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--output", required=True, help="New directory below native/artifacts")
parser.add_argument("--binary", help="Defaults to the current release executable")
parser.add_argument("--scales", nargs="+", type=float, choices=[1.0, 1.5, 2.0], default=[1.0],
                    help="Native logical-to-physical scale factors; viewport sizes are logical")
parser.add_argument("--scenes", nargs="+", default=[
    "chat", "login", "settings", "settings-about", "settings-large", "profile",
    "pins", "avatars", "images", "emoji", "image", "audio", "video",
    "media-loading", "media-error",
])
args = parser.parse_args()
output = Path(args.output).resolve()
output.relative_to(native / "artifacts")
if any(not scene.replace("-", "").isalnum() for scene in args.scenes):
    parser.error("Scene names must be plain alphanumeric identifiers")
target = Path(os.environ.get("CARGO_TARGET_DIR", native / "target"))
binary = Path(args.binary).resolve() if args.binary else target / "release" / (
    "orbitchat.exe" if sys.platform == "win32" else "orbitchat")
if not binary.is_file():
    parser.error("Build the requested native executable first")
output.mkdir(parents=True, exist_ok=False)
environment = {**os.environ, "DISABLE_TELEMETRY": "1"}
head = environment.get("ORBITCHAT_SOURCE_SHA")
if not head:
    try:
        head = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=native, text=True,
            stderr=subprocess.DEVNULL).strip()
    except (OSError, subprocess.CalledProcessError):
        head = None  # A Windows worktree's Git pointer is not usable inside Docker.
inputs = [*sorted((native / "rust").rglob("*.rs")), *sorted((native / "ui").glob("*.slint")),
          native / "Cargo.toml", native / "Cargo.lock", native / "build.rs"]
report = {
    "source": "local-process", "platform": sys.platform,
    "head": head,
    "inputs_sha256": {str(p.relative_to(native)): hashlib.sha256(p.read_bytes()).hexdigest()
                      for p in inputs},
    "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
    "checks": [], "visual_inspection": "NOT RUN by this capture script",
}
for scene in args.scenes:
    for width, height, scale in [(w, h, s) for w, h in [(800, 600), (1280, 800), (1920, 1080)]
                                 for s in args.scales]:
        suffix = f"-scale-{int(scale * 100)}" if scale != 1 else ""
        image = output / f"{scene}-{width}x{height}{suffix}.png"
        command = [str(binary), "--snapshot", str(image), str(width), str(height), scene, str(scale)]
        started = time.monotonic()
        result = subprocess.run(command, cwd=native, env=environment, capture_output=True, text=True)
        report["checks"].append({
            "command": command, "exit_code": result.returncode,
            "logical_viewport": [width, height], "scale_factor": scale,
            "seconds": round(time.monotonic() - started, 3),
            "png": image.name,
            "sha256": hashlib.sha256(image.read_bytes()).hexdigest() if image.exists() else None,
        })
        (output / "manifest.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
        if result.returncode:
            print(result.stderr, file=sys.stderr)
            raise SystemExit(result.returncode)
print(f"Captured {len(report['checks'])} actual Slint images. Open and inspect them: {output}")
