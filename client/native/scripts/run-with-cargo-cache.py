"""Serialize an owned Linux quality run while retaining its compiled Cargo cache.

Cargo's own lock ends before binary probes. This lock covers compilation AND
tests/probes so another invocation cannot replace the candidate mid-verification.
Test databases, node installations and process evidence remain per invocation.
"""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


def source_key(root, compiler, environment):
    """Hash compile inputs, not mtimes or Git HEAD; dirty worktrees are distinct."""
    digest = hashlib.sha256()
    digest.update(compiler.encode("utf-8"))
    names = ["Cargo.toml", "Cargo.lock", "build.rs", ".cargo", "rust", "ui", "assets", "build",
             "update-core", "update-helper", "release-tool", "examples", "tests"]
    for name in names:
        path = root / name
        if path.is_symlink():
            raise ValueError("Native compile input directory must not be a symlink")
        files = sorted(path.rglob("*")) if path.is_dir() else [path]
        for file in files:
            relative = file.relative_to(root)
            if any(part in {"target", "artifacts", "__pycache__", ".git"} for part in relative.parts):
                continue
            if file.is_symlink():
                raise ValueError("Native compile input must not be a symlink")
            if not file.is_file():
                continue
            digest.update(relative.as_posix().encode("utf-8") + b"\0")
            with file.open("rb") as stream:
                digest.update(hashlib.file_digest(stream, "sha256").digest())
    flags = {name: environment.get(name, "") for name in [
        "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET", "CARGO_INCREMENTAL",
        "CARGO_PROFILE_DEV_DEBUG", "CARGO_PROFILE_TEST_DEBUG", "CARGO_PROFILE_RELEASE_DEBUG",
        "CARGO_PROFILE_RELEASE_LTO", "CC", "CXX"]}
    digest.update(json.dumps(flags, sort_keys=True).encode("utf-8"))
    public_trust = environment.get("ORBITCHAT_UPDATE_TRUST_FILE")
    if public_trust:
        with Path(public_trust).open("rb") as stream:
            digest.update(hashlib.file_digest(stream, "sha256").digest())
    return digest.hexdigest()


def main():
    if sys.platform != "linux":
        raise SystemExit("Cargo cache wrapper is for controlled Linux guests")
    command = sys.argv[1:]
    if command[:1] == ["--"]:
        command = command[1:]
    if not command:
        raise SystemExit("Provide a child verification command after --")
    target = Path(os.environ["CARGO_TARGET_DIR"])
    target.mkdir(parents=True, exist_ok=True)
    with (target / ".orbitchat-verification.lock").open("a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        compiler = subprocess.check_output(["rustc", "-vV"], text=True)
        # The controlled Arch image supplies pkg-config; capture the public native
        # SDK identity too, so an image/toolchain upgrade cannot reuse old targets.
        compiler += subprocess.check_output(["pkg-config", "--modversion", "gstreamer-1.0", "glib-2.0"], text=True)
        compiler += Path("/etc/os-release").read_text()
        root = Path(__file__).resolve().parents[1]
        key = source_key(root, compiler, os.environ)
        environment = dict(os.environ, CARGO_TARGET_DIR=str(target / ("inputs-" + key)))
        code = subprocess.run(command, env=environment).returncode
        if source_key(root, compiler, os.environ) != key:
            sys.stderr.write("Native compile inputs changed during verification; evidence is invalid\n")
            return code or 1
        return code


if __name__ == "__main__":
    sys.exit(main())
