"""Verify a local handoff; --activate advances an existing Linux feed under CAS.

No network, signing, direct timestamp edits or package execution. The external reviewed
orbitchat-release binary supplies Ed25519/schema verification. Default is dry-run.
"""
import argparse
import base64
from contextlib import contextmanager
import ctypes
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile
import uuid

try:
    import fcntl
except ImportError:
    fcntl = None

MANIFEST = "native-update-manifest.json"
MAX_MANIFEST = 256 * 1024
MAX_ARTIFACT = 2 * 1024 ** 3
STABLE_VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\Z")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def strict_json(data):
    def pairs(items):
        result = {}
        for key, value in items:
            require(key not in result, "Duplicate JSON field")
            result[key] = value
        return result
    return json.loads(data, object_pairs_hook=pairs)


@contextmanager
def directory(path, parent=None, trusted=False):
    """Walk from / or an already-open directory, rejecting every symlink."""
    value = Path(path)
    require(".." not in value.parts, "Parent traversal is forbidden")
    parts = value.parts if parent is not None else Path(os.path.abspath(value)).parts[1:]
    require(parent is None or (not value.is_absolute() and len(parts) == 1), "Invalid child directory")
    fd = os.dup(parent) if parent is not None else os.open("/", os.O_RDONLY | os.O_DIRECTORY)
    walked = "" if parent is not None else "/"
    try:
        if trusted:
            trusted_ancestor(fd, walked)
        for part in parts:
            child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=fd)
            os.close(fd)
            fd = child
            walked = os.path.join(walked, part)
            if trusted:
                trusted_ancestor(fd, walked)
        yield fd
    finally:
        os.close(fd)


def regular(fd):
    info = os.fstat(fd)
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "Expected a regular, non-hardlinked file")
    return info


def owned(fd):
    info = os.fstat(fd)
    require(info.st_uid in {0, os.geteuid()}, "File or directory is not owned by root or this operator")
    require(not info.st_mode & 0o022, "Destination must not be writable by other users/groups")


def trusted_ancestor(fd, path):
    info = os.fstat(fd)
    require(info.st_uid in {0, os.geteuid()}, "Untrusted ancestor owner")
    trusted_tmp = path in {"/tmp", "/var/tmp"} and info.st_uid == 0 and info.st_mode & stat.S_ISVTX
    require(not info.st_mode & 0o022 or trusted_tmp, "Untrusted writable ancestor")


@contextmanager
def file_at(parent, name, flags=os.O_RDONLY, mode=0o644):
    require(Path(name).name == name and name not in {"", ".", ".."}, "Invalid file name")
    fd = os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK, mode, dir_fd=parent)
    try:
        regular(fd)
        yield fd
    finally:
        os.close(fd)


def read(parent, name, limit=MAX_MANIFEST, trusted=False):
    with file_at(parent, name) as fd:
        if trusted:
            owned(fd)
        require(os.fstat(fd).st_size <= limit, "File exceeds its size bound")
        with os.fdopen(os.dup(fd), "rb") as stream:
            data = stream.read(limit + 1)
        require(len(data) <= limit, "File grew beyond its size bound")
        return data


def external_file(path, limit):
    value = Path(os.path.abspath(path))
    require(".." not in Path(path).parts, "Parent traversal is forbidden")
    with directory(value.parent, trusted=True) as parent, file_at(parent, value.name) as fd:
        owned(fd)
        require(os.fstat(fd).st_size <= limit, "External trust exceeds its size bound")
        with os.fdopen(os.dup(fd), "rb") as stream:
            data = stream.read(limit + 1)
        require(len(data) <= limit, "External trust grew beyond its size bound")
        return data


def write_new(parent, name, data):
    with file_at(parent, name, os.O_WRONLY | os.O_CREAT | os.O_EXCL) as fd:
        os.fchmod(fd, 0o644)
        with os.fdopen(os.dup(fd), "wb") as stream:
            stream.write(data)
            stream.flush()
        os.fsync(fd)


@contextmanager
def pinned_verifier(path):
    require(".." not in Path(path).parts, "Parent traversal is forbidden")
    value = Path(os.path.abspath(path))
    with directory(value.parent, trusted=True) as parent, file_at(parent, value.name) as fd:
        owned(fd)
        require(os.fstat(fd).st_mode & 0o111, "Verifier is not executable")
        # Keep the validated inode open for the entire operation. Neither a
        # pathname replacement nor a later symlink can change the program run.
        yield fd


def verify(verifier, config, scratch, data, label):
    snapshot = scratch / (label + ".json")
    snapshot.write_bytes(data)
    result = subprocess.run(
        [f"/proc/self/fd/{verifier}", "verify-manifest", "--config", str(config), "--manifest", str(snapshot)],
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        timeout=30, check=False, pass_fds=(verifier,),
    )
    require(result.returncode == 0, f"{label} manifest verification failed; expired metadata requires signed renewal before activation")


def release(data, source):
    envelope = strict_json(data)
    payload = envelope["payload"]
    version = payload["releaseVersion"]
    require(isinstance(version, str) and len(version) <= 64 and STABLE_VERSION.fullmatch(version), "Only canonical stable release versions are accepted")
    require(payload["channel"] == "stable" and payload["schemaVersion"] == 2, "Stable schema-2 release required")
    artifacts = payload["artifacts"]
    require(set(artifacts) == {"windows-zip", "linux-pacman"}, "Exactly Windows ZIP and Arch pacman artifacts are required")
    arch_name = artifacts["linux-pacman"]["url"].rsplit("/", 1)[-1]
    # Historical signed packages may use a later pacman pkgrel (e.g. 0.1.0-2).
    # Preserve that exact signed filename, while bounding its canonical grammar.
    require(re.fullmatch(r"orbitchat-rust-" + re.escape(version) + r"-[1-9][0-9]{0,8}-x86_64\.pkg\.tar\.zst", arch_name), "Invalid signed Arch package filename")
    names = {
        "windows-zip": f"OrbitChat-Rust-{version}-native-runtime-windows-x86_64.zip",
        "linux-pacman": arch_name,
    }
    files = {}
    for kind, name in names.items():
        artifact = artifacts[kind]
        require(set(artifact) == {"url", "size", "sha256", "sha512"}, "Unexpected artifact fields")
        require(artifact["url"] == source + f"releases/{version}/{name}", "Artifact URL does not match the immutable release layout")
        require(type(artifact["size"]) is int and 0 < artifact["size"] <= MAX_ARTIFACT, "Invalid artifact size")
        require(re.fullmatch(r"[a-f0-9]{64}", artifact["sha256"]), "Invalid SHA256")
        digest = base64.b64decode(artifact["sha512"], validate=True)
        require(len(digest) == 64 and base64.b64encode(digest).decode() == artifact["sha512"], "Invalid SHA512")
        files[name] = artifact
    published = datetime.fromisoformat(payload["publishedAt"].replace("Z", "+00:00"))
    require(published.tzinfo is not None, "Signed publication time must have a timezone")
    return version, tuple(map(int, version.split("."))), published, files


def artifact(parent, name, expected, destination=None):
    with file_at(parent, name) as fd:
        require(os.fstat(fd).st_size == expected["size"], "Artifact size mismatch")
        sha256, sha512, size = hashlib.sha256(), hashlib.sha512(), 0
        output = None
        try:
            if destination is not None:
                output = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o644, dir_fd=destination)
                os.fchmod(output, 0o644)
            while chunk := os.read(fd, 65536):
                size += len(chunk)
                require(size <= expected["size"], "Artifact changed while reading")
                sha256.update(chunk)
                sha512.update(chunk)
                if output is not None:
                    view = memoryview(chunk)
                    while view:
                        written = os.write(output, view)
                        require(written > 0, "Artifact write made no progress")
                        view = view[written:]
            require(size == expected["size"] and sha256.hexdigest() == expected["sha256"]
                    and base64.b64encode(sha512.digest()).decode() == expected["sha512"], "Artifact digest mismatch")
            if output is not None:
                os.fsync(output)
        finally:
            if output is not None:
                os.close(output)


def exact_release(parent, signed, files, trusted=False):
    require(set(os.listdir(parent)) == {MANIFEST, *files}, "Immutable release must contain exactly three expected files")
    if trusted:
        for name in (MANIFEST, *files):
            with file_at(parent, name) as fd:
                owned(fd)
    require(read(parent, MANIFEST) == signed, "Immutable release metadata differs")
    for name, expected in files.items():
        artifact(parent, name, expected)


def mkdir(parent, name):
    try:
        os.mkdir(name, 0o755, dir_fd=parent)
        os.fsync(parent)
    except FileExistsError:
        pass


def exists(parent, name):
    try:
        os.stat(name, dir_fd=parent, follow_symlinks=False)
        return True
    except FileNotFoundError:
        return False


def immutable_metadata(data):
    value = strict_json(data)
    require(set(value) == {"keyId", "payload", "signature"}, "Unexpected signed envelope fields")
    for field in ("publishedAt", "expiresAt"):
        value["payload"].pop(field)
    value.pop("signature")
    return value


def rollback_matches(feed, version, current, verifier, config, scratch, source, renewal=None):
    with directory("releases", feed, trusted=True) as releases, directory(version, releases, trusted=True) as prior:
        rollback = read(prior, MANIFEST, trusted=True)
        _, _, _, files = release(current, source)
        exact_release(prior, rollback, files, trusted=True)
        require(immutable_metadata(current) == immutable_metadata(rollback), "Retained rollback differs from current release")
        if renewal is None:
            verify(verifier, config, scratch, rollback, "retained-rollback")
        else:
            # The authenticated current establishes the retained immutable
            # claims even when the retained envelope's time window has expired.
            verify(verifier, config, scratch, renewal, "rollback-renewal")
            require(immutable_metadata(renewal) == immutable_metadata(current), "Rollback renewal may only refresh signed times under the retained key")
            renewed_time = release(renewal, source)[2]
            require(renewed_time >= max(release(current, source)[2], release(rollback, source)[2]), "Rollback renewal publication time regressed")
        return rollback


def backup_exact(history, data):
    name = hashlib.sha256(data).hexdigest() + ".json"
    try:
        write_new(history, name, data)
    except FileExistsError:
        require(read(history, name, trusted=True) == data, "Metadata backup collision differs")


def destination_checks(feed, version, signed, files, current, current_hash):
    with directory("releases", feed, trusted=True) as releases:
        owned(releases)
        if exists(releases, version):
            with directory(version, releases, trusted=True) as existing:
                exact_release(existing, signed, files, trusted=True)
    if exists(feed, "metadata-history"):
        with directory("metadata-history", feed, trusted=True) as history:
            owned(history)
            backup = current_hash + ".json"
            if exists(history, backup):
                require(read(history, backup, trusted=True) == current, "Current backup collision differs")
    if exists(feed, ".publication.lock"):
        with file_at(feed, ".publication.lock") as lock:
            owned(lock)


def rename_new(parent, old, new):
    # Linux RENAME_NOREPLACE prevents even an empty unexpected destination from
    # being overwritten between an existence check and the immutable rename.
    libc = ctypes.CDLL(None, use_errno=True)
    operation = getattr(libc, "renameat2", None)
    require(operation is not None, "Linux renameat2 support is required")
    operation.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    operation.restype = ctypes.c_int
    if operation(parent, os.fsencode(old), parent, os.fsencode(new), 1):
        raise OSError(ctypes.get_errno(), "Immutable destination appeared; current preserved")


def activate(args):
    require(os.name == "posix" and fcntl is not None and hasattr(os, "O_NOFOLLOW"), "This activation tool requires Linux")
    require(re.fullmatch(r"[a-f0-9]{64}", args.expected_current_sha256), "Exact lowercase current SHA256 is required")
    with pinned_verifier(args.verifier) as verifier:
        return activate_with_verifier(args, verifier)


def commit_freshness(verifier, config, scratch, current, candidate, rollback, renewal, phase):
    # Only bounded manifest verification here; staged package bytes have already
    # been hashed. Run after slow copies/fsync, immediately before replacement.
    verify(verifier, config, scratch, current, "current-" + phase)
    verify(verifier, config, scratch, candidate, "candidate-" + phase)
    verify(verifier, config, scratch, renewal if renewal is not None else rollback, "rollback-" + phase)


def activate_with_verifier(args, verifier):
    public = external_file(args.public_trust, 65536)
    renewal_path = getattr(args, "rollback_manifest", None)
    renewal = external_file(renewal_path, MAX_MANIFEST) if renewal_path else None
    policy = strict_json(public)
    require(policy["profile"] in {"production", "private-self-signed"}, "Production/private external trust required")
    require(isinstance(policy["source"], str), "External trust must specify the feed URL")
    source = policy["source"].rstrip("/") + "/"
    with directory(args.bundle) as bundle, directory(args.feed_dir, trusted=True) as feed, tempfile.TemporaryDirectory(prefix="orbitchat-feed-verify-") as temporary:
        owned(feed)
        bundle_info, feed_info = os.fstat(bundle), os.fstat(feed)
        require((bundle_info.st_dev, bundle_info.st_ino) != (feed_info.st_dev, feed_info.st_ino), "Bundle and destination must be different directories")
        current, candidate = read(feed, MANIFEST, trusted=True), read(bundle, MANIFEST)
        require(hashlib.sha256(current).hexdigest() == args.expected_current_sha256, "Stale current CAS; feed preserved")
        scratch = Path(temporary)
        with directory(scratch, trusted=True):
            pass
        config = scratch / "public-trust.json"
        config.write_bytes(public)
        verify(verifier, config, scratch, current, "current")
        verify(verifier, config, scratch, candidate, "candidate")
        old_version, old_order, old_time, _ = release(current, source)
        version, order, published, files = release(candidate, source)
        require(order > old_order and published >= old_time, "Version downgrade/replay rejected")
        prior_snapshot = rollback_matches(feed, old_version, current, verifier, config, scratch, source, renewal)
        destination_checks(feed, version, candidate, files, current, args.expected_current_sha256)
        with directory("releases", bundle) as releases, directory(version, releases) as incoming:
            exact_release(incoming, candidate, files)
            if args.activate:
                with file_at(feed, ".publication.lock", os.O_RDWR | os.O_CREAT, 0o600) as lock:
                    owned(lock)
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    require(read(feed, MANIFEST) == current, "Stale current CAS; feed preserved")
                    # Reverify freshness after potentially expensive package hashing.
                    verify(verifier, config, scratch, candidate, "candidate-final")
                    verify(verifier, config, scratch, current, "current-final")
                    locked_rollback = rollback_matches(feed, old_version, current, verifier, config, scratch, source, renewal)
                    require(locked_rollback == prior_snapshot, "Retained rollback changed during verification; retry")
                    with directory("releases", feed, trusted=True) as releases:
                        owned(releases)
                        if exists(releases, version):
                            with directory(version, releases, trusted=True) as existing:
                                exact_release(existing, candidate, files, trusted=True)
                        else:
                            stage = ".pending-" + uuid.uuid4().hex
                            os.mkdir(stage, 0o700, dir_fd=releases)
                            with directory(stage, releases) as staging:
                                for name, expected in files.items():
                                    artifact(incoming, name, expected, staging)
                                write_new(staging, MANIFEST, candidate)
                                os.fchmod(staging, 0o755)
                                os.fsync(staging)
                            rename_new(releases, stage, version)
                            os.fsync(releases)
                    mkdir(feed, "metadata-history")
                    with directory("metadata-history", feed, trusted=True) as history:
                        owned(history)
                        backup_exact(history, current)
                        if renewal is not None:
                            backup_exact(history, prior_snapshot)
                        os.fsync(history)
                    require(read(feed, MANIFEST) == current, "Stale current CAS; immutable objects retained")
                    commit_freshness(verifier, config, scratch, current, candidate, prior_snapshot, renewal, "staged")
                    if renewal is not None:
                        with directory("releases", feed, trusted=True) as releases, directory(old_version, releases, trusted=True) as prior:
                            require(read(prior, MANIFEST) == prior_snapshot, "Retained rollback changed; current preserved")
                            pending = ".manifest-" + uuid.uuid4().hex
                            write_new(prior, pending, renewal)
                            commit_freshness(verifier, config, scratch, current, candidate, prior_snapshot, renewal, "renewal-commit")
                            require(read(feed, MANIFEST) == current and read(prior, MANIFEST) == prior_snapshot, "Metadata CAS changed; current preserved")
                            os.replace(pending, MANIFEST, src_dir_fd=prior, dst_dir_fd=prior)
                            os.fsync(prior)
                    require(read(feed, MANIFEST) == current, "Stale current CAS; renewed rollback retained")
                    pending = ".manifest-" + uuid.uuid4().hex
                    write_new(feed, pending, candidate)
                    commit_freshness(verifier, config, scratch, current, candidate, prior_snapshot, renewal, "pointer-commit")
                    require(read(feed, MANIFEST) == current, "Stale current CAS; current preserved")
                    os.replace(pending, MANIFEST, src_dir_fd=feed, dst_dir_fd=feed)
                    os.fsync(feed)
            else:
                require(read(feed, MANIFEST) == current, "Current changed during dry-run; retry with a fresh CAS")
        return {"status": "activated" if args.activate else "dry-run", "version": version,
                "previous_version": old_version, "previous_sha256": args.expected_current_sha256,
                "manifest_sha256": hashlib.sha256(candidate).hexdigest(), "rollback_renewal_supplied": renewal is not None}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("bundle", "feed-dir", "public-trust", "verifier", "expected-current-sha256"):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--activate", action="store_true", help="Publish after verification; default only validates")
    parser.add_argument("--rollback-manifest", help="Optional separately signed time-only renewal for the current version's retained manifest")
    args = parser.parse_args()
    try:
        print(json.dumps(activate(args), sort_keys=True))
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        parser.exit(1, f"Feed operation failed; inspect current before retrying: {error}\n")


if __name__ == "__main__":
    main()
