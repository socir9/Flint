"""Small Android-only immutable/CAS publisher. DryRun/Inspect never write files.

The client verifies APK signatures with the existing SDK; this handoff verifies
the exact bytes/identity and retained rollback. No keys, backend or desktop writes.
"""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import uuid

MANIFEST = "mobile-update-manifest.json"
STATE_PATH = Path("/var/lib/flint-publisher/android-release-state.json")


def digest(path):
    path = Path(path)
    info = path.lstat()
    if path.resolve() != path or not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
        raise ValueError("Expected ordinary non-linked release file")
    state = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            state.update(block)
    return state.hexdigest()


def load(data):
    def unique(items):
        result = {}
        for name, value in items:
            if name in result:
                raise ValueError("Duplicate manifest field")
            result[name] = value
        return result
    if len(data) > 16384:
        raise ValueError("Manifest exceeds Android client bound")
    return json.loads(data, object_pairs_hook=unique)


def validate(value, policy):
    version = value["version"]
    if not isinstance(version, str) or not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
        raise ValueError("Invalid release version")
    if (value["schema"] != 1 or type(value["version_code"]) is not int
            or not 0 < value["version_code"] <= 2100000000
            or type(value["bytes"]) is not int or not 0 < value["bytes"] <= 128 * 1024 * 1024
            or not re.fullmatch(r"[a-f0-9]{64}", value["sha256"])):
        raise ValueError("Invalid Android manifest")
    for name, expected in [("package", policy["package"]), ("abi", policy["abi"]),
                           ("min_sdk", policy["minSdk"]), ("apk_signer_sha256", policy["signerSha256"])]:
        if value[name] != expected:
            raise ValueError("Android identity/signer changed")
    apk = f"Flint-{version}-arm64.apk"
    if value["url"] != policy["origin"] + f"android/releases/{version}/{apk}":
        raise ValueError("APK origin/path changed")
    return apk


def exact_release(directory, raw, value, policy):
    apk = validate(value, policy)
    if directory.resolve() != directory or not directory.is_dir():
        raise ValueError("Unsafe release directory")
    if set(p.name for p in directory.iterdir()) != {apk, MANIFEST}:
        raise ValueError("Immutable release contents differ")
    digest(directory / MANIFEST)
    if (directory / MANIFEST).read_bytes() != raw or (directory / apk).stat().st_size != value["bytes"] or digest(directory / apk) != value["sha256"]:
        raise ValueError("Release bytes differ; no overwrite")


def plan(feed, bundle, policy):
    """Read-only validation, also usable on isolated test fixtures."""
    current_path = feed / MANIFEST
    current_hash = digest(current_path)
    current = current_path.read_bytes()
    if hashlib.sha256(current).hexdigest() != current_hash:
        raise ValueError("Current metadata changed during read")
    old = load(current)
    validate(old, policy)
    candidate = (bundle / MANIFEST).read_bytes()
    new = load(candidate)
    exact_release(bundle, candidate, new, policy)
    exact_release(feed / "releases" / old["version"], current, old, policy)
    target = feed / "releases" / new["version"]
    same = current == candidate
    if not same and (tuple(map(int, new["version"].split("."))) <= tuple(map(int, old["version"].split("."))) or new["version_code"] <= old["version_code"]):
        raise ValueError("Version downgrade/reuse rejected")
    if target.exists():
        exact_release(target, candidate, new, policy)
    return {"current": current, "current_hash": current_hash, "candidate": candidate,
            "old": old, "new": new, "target": target, "same": same}


def trusted(path):
    info = path.stat()
    if path.resolve() != path or not path.is_dir() or info.st_uid != 0 or info.st_mode & 0o022:
        raise ValueError("Untrusted feed directory")


def sync(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def write_new(path, data):
    with path.open("xb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())
    os.chmod(path, 0o644)


def activate(feed, bundle, policy, state, release_sha=None):
    import fcntl
    if os.geteuid() != 0:
        raise ValueError("Publish requires the existing sudo authorization")
    # Resolve the host's atomic no-replace primitive before any mutation.
    try:
        operation = ctypes.CDLL(None, use_errno=True).renameat2
    except AttributeError as error:
        raise ValueError("Publisher requires Linux libc with renameat2; no files changed") from error
    operation.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    operation.restype = ctypes.c_int
    web = os.open("/var/www/html", os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    before = os.fstat(web)
    # Same authorized web-parent handling as the existing native publisher.
    if (before.st_uid, before.st_gid, stat.S_IMODE(before.st_mode)) != (1000, 1001, 0o755):
        os.close(web)
        raise ValueError("Unexpected web-parent ownership; preserve it")
    native = feed.parent / "native-update-manifest.json"
    try:
        os.fchown(web, 0, before.st_gid)
        # Revalidate after protecting the writable web parent. A directory
        # replaced between initial inspection and sudo must never gain trust.
        trusted(feed.parent)
        trusted(feed)
        trusted(feed / 'releases')
        native_hash = digest(native)
        lock = os.open(feed / ".publication.lock", os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
        try:
            info = os.fstat(lock)
            if not stat.S_ISREG(info.st_mode) or info.st_uid != 0 or info.st_nlink != 1 or info.st_mode & 0o022:
                raise ValueError("Unsafe publication lock")
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            if digest(feed / MANIFEST) != state["current_hash"]:
                raise ValueError("Stale CAS; current feed preserved")
            refreshed = plan(feed, bundle, policy)
            if refreshed["candidate"] != state["candidate"] or refreshed["current_hash"] != state["current_hash"]:
                raise ValueError("Handoff/CAS changed during publication")
            state = refreshed
            if release_sha:
                if not re.fullmatch("[0-9a-f]{40}", release_sha):
                    raise ValueError("Invalid source SHA")
                state_path = STATE_PATH
                state_path.parent.mkdir(parents=True, exist_ok=True)
                trusted(state_path.parent)
                durable = json.loads(state_path.read_bytes()) if state_path.exists() else {"platforms": {}}
                android = durable["platforms"].setdefault("android", {})
                if release_sha in android:
                    if android[release_sha]["manifest_sha256"] != hashlib.sha256(state["candidate"]).hexdigest():
                        raise ValueError("Release SHA already assigned")
                    return {"duplicate": True, "version": android[release_sha]["version"]}
            if state["same"]:
                return {"duplicate": True, "version": state["new"]["version"]}
            target = state["target"]
            if not target.exists():
                stage = target.parent / (".pending-" + uuid.uuid4().hex)
                stage.mkdir(mode=0o755)
                for name in [validate(state["new"], policy), MANIFEST]:
                    with (bundle / name).open("rb") as incoming, (stage / name).open("xb") as outgoing:
                        shutil.copyfileobj(incoming, outgoing, 1024 * 1024)
                        outgoing.flush()
                        os.fsync(outgoing.fileno())
                    os.chmod(stage / name, 0o644)
                exact_release(stage, state["candidate"], state["new"], policy)
                sync(stage)
                if operation(-100, os.fsencode(stage), -100, os.fsencode(target), 1):
                    raise ValueError("Immutable destination appeared; no overwrite")
                sync(target.parent)
            history = feed.parent / "metadata-history"
            trusted(history)
            backup = history / ("mobile-" + state["old"]["version"] + "-" + state["current_hash"] + ".json")
            if backup.exists():
                if digest(backup) != state["current_hash"]:
                    raise ValueError("Rollback backup collision")
            else:
                write_new(backup, state["current"])
                sync(history)
            pending = feed / (".mobile-" + uuid.uuid4().hex + ".json")
            write_new(pending, state["candidate"])
            if digest(feed / MANIFEST) != state["current_hash"]:
                raise ValueError("Stale CAS; immutable files retained, feed preserved")
            os.replace(pending, feed / MANIFEST)
            sync(feed)
            if release_sha:
                android[release_sha] = {"version": state["new"]["version"], "manifest_sha256": digest(feed / MANIFEST)}
                pending_state = state_path.with_name("." + uuid.uuid4().hex)
                write_new(pending_state, json.dumps(durable, separators=(",", ":")).encode())
                os.replace(pending_state, state_path)
                sync(state_path.parent)
        finally:
            os.close(lock)
        if digest(native) != native_hash:
            raise ValueError("Desktop feed changed independently")
    finally:
        os.fchown(web, before.st_uid, before.st_gid)
        os.close(web)
    return {"duplicate": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=["Inspect", "DryRun", "Publish"], default="DryRun")
    parser.add_argument("--bundle", type=Path)
    parser.add_argument("--candidate-sha256", help="Client-verified metadata hash; required for Publish")
    parser.add_argument("--release-sha", help="Full public main SHA; required for Publish")
    args = parser.parse_args()
    policy = json.loads(Path(__file__).with_name("release-policy.json").read_text())
    # No arbitrary privileged destination or signing-identity override.
    if policy["feedDirectory"] != "/var/www/html/orbitchat-native/android" or policy["origin"] != "https://ghostdrive.zapto.org/native/":
        raise ValueError("Existing Android feed contract required")
    feed = Path(policy["feedDirectory"])
    trusted(feed)
    trusted(feed / "releases")
    if args.mode == "Inspect":
        value = load((feed / MANIFEST).read_bytes())
        validate(value, policy)
        print(json.dumps({"version": value["version"], "version_code": value["version_code"], "sha256": digest(feed / MANIFEST)}))
        return
    if args.bundle is None or args.bundle.resolve() != args.bundle:
        raise ValueError("Ordinary absolute handoff directory required")
    state = plan(feed, args.bundle, policy)
    if args.mode == "Publish":
        if args.candidate_sha256 != hashlib.sha256(state["candidate"]).hexdigest():
            raise ValueError("Client-verified handoff hash required")
        if not re.fullmatch(r"[0-9a-f]{40}", args.release_sha or ""):
            raise ValueError("Full release SHA required")
        result = activate(feed, args.bundle, policy, state, args.release_sha)
        if result.get("duplicate"):
            print(json.dumps({"result": "PASS", "mode": args.mode, "already_published": True,
                              "release_sha": args.release_sha, "version": result["version"],
                              "rollback_retained": True}))
            return
    print(json.dumps({"result": "PASS", "mode": args.mode, "version": state["new"]["version"],
                      "already_published": state["same"], "previous": state["old"]["version"], "rollback_retained": True}))


if __name__ == "__main__":
    main()
