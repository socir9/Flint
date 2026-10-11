"""Run local headless checks with bounded build storage and process evidence.

Reuses an explicit Cargo target directory; never cleans caches or fixtures.
Debug symbols and incremental copies are disabled before the first Cargo call.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--snapshots", type=Path)
    parser.add_argument("name")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command
    if command[:1] == ["--"]:
        command = command[1:]
    if not command or args.jobs < 1:
        parser.error("a command and positive job count are required")
    env = os.environ.copy()
    env.update({
        "DISABLE_TELEMETRY": "1",
        "CARGO_TARGET_DIR": str(args.target_dir.resolve()),
        "CARGO_BUILD_JOBS": str(args.jobs),
        "CARGO_INCREMENTAL": "0",
        "CARGO_PROFILE_DEV_DEBUG": "0",
        "CARGO_PROFILE_TEST_DEBUG": "0",
        "SDL_AUDIODRIVER": "dummy",
        "SDL_VIDEODRIVER": "dummy",
    })
    for flag in list(env):
        if (flag.startswith(("SHAREVIEW_", "FLINT_")) and flag.endswith("_NATIVE")) or flag == "FLINT_DEVICE_ACCEPTANCE":
            env.pop(flag, None)
    if args.snapshots:
        env["FLINT_PREVIEW_ARTIFACTS"] = str(args.snapshots.resolve())
    else:
        env.pop("FLINT_PREVIEW_ARTIFACTS", None)
    if args.release and command[0] == "cargo":
        if len(command) > 1 and command[1] == "test":
            parser.error("headless tests use the normal profile; reserve release/LTO for shipped binaries")
        command.append("--release")
    output = args.evidence_dir.resolve() / (args.name + ".json")
    # The existing repository wrapper obtains PASS/FAIL from the child exit.
    return subprocess.call([
        "node", str(ROOT / ".github/scripts/test-evidence.mjs"),
        "run", str(output), "--", *command,
    ], cwd=ROOT, env=env)


if __name__ == "__main__":
    sys.exit(main())
