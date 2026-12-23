#!/usr/bin/env python3
"""Forced command. The service account and channel come from sshd, never stdin."""
import base64
import datetime as dt
import fcntl
import hashlib
import json
import os
from pathlib import Path
import pwd
import re
import shutil
import subprocess
import sys
import tempfile
from uuid import uuid4

from cryptography.hazmat.primitives.serialization import load_der_public_key

BASE = "https://ghostdrive.zapto.org/native/"
ROOT = Path("/var/www/html/orbitchat-native")
STATE = Path("/var/lib/flint-publisher")
KEY = "MCowBQYDK2VwAyEAAYMd3gjtTGZMSzNZE+xvixZU1sbRIf1rFEKCv/nNTw4="
PIN = "5ab606000aa886bd4f580c0fd7f6eff53ca456d60bd77fabbbc704d542c2646e"
NATIVE = "native-update-manifest.json"
MOBILE = "mobile-update-manifest.json"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def version(value):
    require(re.fullmatch(r"(?:0|[1-9]\d{0,4})(?:\.(?:0|[1-9]\d{0,4})){2}", value, re.ASCII), "Invalid version")
    return tuple(map(int, value.split(".")))


def unique(items):
    result = dict(items)
    require(len(items) == len(result), "Duplicate field")
    return result


def metadata(raw, platform, base):
    obj = json.loads(raw, object_pairs_hook=unique)
    if platform == "desktop":
        require(set(obj) == {"keyId","payload","signature"} and obj["keyId"] == "orbitchat-private-20261006",
                "Unexpected signing key")
        p = obj["payload"]
        data = json.dumps(p, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        load_der_public_key(base64.b64decode(KEY)).verify(base64.b64decode(obj["signature"], validate=True), data)
        now = dt.datetime.now(dt.timezone.utc)
        start, end = [dt.datetime.fromisoformat(p[k].replace("Z", "+00:00")) for k in ("publishedAt","expiresAt")]
        require(start <= now < end <= start + dt.timedelta(days=30) and p["schemaVersion"] == 2
                and p["channel"] == "stable", "Invalid manifest validity or channel")
        v = p["releaseVersion"]
        require(version(v) >= version(p["minimumSupportedVersion"]), "Minimum version mismatch")
        a = p["artifacts"]
        require(set(a) == {"windows-zip","linux-pacman"}, "Incomplete desktop")
        files = [(f"Flint-{v}-Windows-x86_64.zip", a["windows-zip"]),
                 (f"flint-chat-{v}-1-x86_64.pkg.tar.zst", a["linux-pacman"])]
        code = 0
    else:
        v, code = obj["version"], obj["version_code"]
        version(v)
        require(obj["schema"] == 1 and obj["package"] == "dev.flint" and obj["min_sdk"] == 28
                and obj["abi"] == "arm64-v8a" and obj["apk_signer_sha256"] == PIN
                and type(code) is int and 0 < code <= 2100000000 and obj["bytes"] <= 128*1024**2,
                "Invalid mobile identity")
        files = [(f"Flint-{v}-arm64.apk", dict(obj, size=obj["bytes"]))]
    for name, info in files:
        require(info["url"] == base+"releases/"+v+"/"+name and type(info["size"]) is int
                and 0 < info["size"] <= 2*1024**3 and re.fullmatch("[0-9a-f]{64}", info["sha256"]),
                "Invalid artifact")
    return v, code, files


def apk_check(path, v, code):
    def run(*cmd):
        return subprocess.check_output([*cmd, str(path)], stdin=subprocess.DEVNULL, timeout=90,
                                       text=True, env={"PATH":"/usr/bin:/bin","LC_ALL":"C.UTF-8"})
    certs = run("/usr/bin/apksigner","verify","--print-certs")
    require(re.findall(r"^Signer #\d+ certificate SHA-256 digest: (\w+)$", certs, re.M) == [PIN], "APK signer")
    info = run("/usr/bin/aapt","dump","badging")
    require(info.startswith(f"package: name='dev.flint' versionCode='{code}' versionName='{v}'")
            and "sdkVersion:'28'" in info.splitlines() and "native-code: 'arm64-v8a'" in info.splitlines(),
            "APK version or ABI")


def sync(path):
    fd = os.open(path, os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def atomic(path, data):
    tmp = path.with_name(".pending-"+uuid4().hex)
    with tmp.open("xb") as file:
        file.write(data)
        file.flush()
        os.fchmod(file.fileno(), 0o644)
        os.fsync(file.fileno())
    os.replace(tmp, path)
    sync(path.parent)


def checksum(raw):
    return hashlib.sha256(raw).hexdigest()


def verify_files(root, files):
    for name, info in files:
        path = root / name
        require(path.resolve() == path and path.is_file() and path.stat().st_nlink == 1
                and path.stat().st_size == info["size"], "Artifact size or path")
        with path.open("rb") as f:
            require(hashlib.file_digest(f, "sha256").hexdigest() == info["sha256"], "Artifact digest")


def receive(stream, path, size):
    with path.open("xb") as out:
        while size:
            block = stream.read(min(size, 1024**2))
            require(block, "Truncated transfer")
            out.write(block)
            size -= len(block)
        out.flush()
        os.fchmod(out.fileno(), 0o644)
        os.fsync(out.fileno())


class Publisher:
    def __init__(self, mode, platform):
        require(mode in ("staging", "production") and platform in ("desktop","android"), "Invalid channel")
        folder, self.manifest = ("flint", NATIVE) if platform == "desktop" else ("android", MOBILE)
        self.platform = platform
        prefix = "staging/" if mode == "staging" else ""
        self.base = BASE+prefix+folder+"/"
        self.feed = ROOT / prefix / folder
        self.releases = self.feed / "releases"
        self.current = self.feed / self.manifest
        self.state = STATE / mode / (platform+".json")
        for path in (self.feed, self.releases, self.state.parent):
            require(path.resolve() == path and path.is_dir() and not path.stat().st_mode & 0o022,
                    "Untrusted target directory")

    def save(self):
        atomic(self.state, json.dumps(self.data, sort_keys=True).encode())

    def recover(self):
        pending = self.data.get("pending")
        if not pending:
            return
        sha, record = pending["sha"], pending["record"]
        dest = self.releases / record["version"]
        tmp = self.releases / pending["directory"]
        old = self.current.read_bytes()
        require(checksum(old) in (pending["previous"], record["digest"]), "Concurrent update")
        if not dest.exists():
            os.rename(tmp, dest)
            sync(self.releases)
        raw = (dest / self.manifest).read_bytes()
        require(checksum(raw) == record["digest"], "Interrupted manifest mismatch")
        v, code, files = metadata(raw, self.platform, self.base)
        require(v == record["version"] and code == record["code"], "Invalid recovery record")
        verify_files(dest, files)
        if old != raw:
            atomic(self.current, raw)
        self.data["published"][sha] = record
        del self.data["pending"]
        self.save()

    def handle(self, request, stream):
        with self.state.with_suffix(".lock").open("a+b") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.data = json.loads(self.state.read_bytes(), object_pairs_hook=unique)
            self.recover()
            sha = request["sha"]
            require(re.fullmatch("[0-9a-f]{40}", sha), "Invalid SHA")
            old = self.current.read_bytes()
            previous = json.loads(old, object_pairs_hook=unique)
            current = previous["payload"]["releaseVersion"] if self.platform == "desktop" else previous["version"]
            current_code = previous.get("version_code", 0)
            published = self.data["published"]
            record = published.get(sha)
            if request["operation"] == "status":
                return dict(record=record, current=current, code=current_code, previous=checksum(old),
                            highest=max([current]+[r["version"] for r in published.values()], key=version),
                            highest_code=max([current_code]+[r["code"] for r in published.values()]))
            require(request["operation"] == "publish", "Unknown operation")
            raw = base64.b64decode(request["manifest"], validate=True)
            v, code, files = metadata(raw, self.platform, self.base)
            new = dict(version=v, code=code, digest=checksum(raw))
            if record:
                require(record == new, "SHA already assigned to another release")
                return dict(duplicate=True, record=record)
            require(request["previous"] == checksum(old), "Stale publication")
            require(version(v) > version(current) and (not code or code > current_code), "Downgrade")
            require(all(version(v) > version(r["version"]) and (not code or code > r["code"])
                        for r in published.values()), "Reserved version")
            require(not (self.releases/v).exists(), "Version collision")
            tmp = Path(tempfile.mkdtemp(dir=self.releases, prefix=".incoming-"))
            try:
                for name, info in files:
                    receive(stream, tmp/name, info["size"])
                require(not stream.read(1), "Excess transfer")
                verify_files(tmp, files)
                if self.platform == "android":
                    apk_check(tmp/files[0][0], v, code)
                atomic(tmp/self.manifest, raw)
                tmp.chmod(0o755)
                sync(tmp)
                sync(self.releases)
                atomic(self.state.parent / (checksum(old)+".json"), old)
                self.data["pending"] = dict(sha=sha, record=new, previous=checksum(old), directory=tmp.name)
                self.save()
                self.recover()
            finally:
                if "pending" not in self.data and tmp.exists():
                    shutil.rmtree(tmp)
            return dict(duplicate=False, record=new)


if __name__ == "__main__":
    mode, = sys.argv[1:]
    require(pwd.getpwuid(os.getuid()).pw_name == {"staging":"flintstage","production":"flintprod"}[mode],
            "Wrong account")
    stream = sys.stdin.buffer
    line = stream.readline(32769)
    require(line.endswith(b"\n") and len(line) <= 32768, "Bad request")
    request = json.loads(line, object_pairs_hook=unique)
    print(json.dumps(Publisher(mode, request["platform"]).handle(request, stream)))
