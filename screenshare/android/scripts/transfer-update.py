"""Send only the verified mobile manifest and APK through a forced SSH command."""
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile
import urllib.request

HERE = Path(__file__).resolve().parent
publisher = runpy.run_path(str(HERE / "publish-android.py"))
policy = json.loads((HERE / "release-policy.json").read_text())
MANIFEST = publisher["MANIFEST"]
ORIGIN = "https://ghostdrive.zapto.org/native/"
if policy["origin"] != ORIGIN:
    raise ValueError("Unexpected update origin")


def inspect_bundle(folder):
    raw = (folder / MANIFEST).read_bytes()
    meta = publisher["load"](raw)
    name = publisher["validate"](meta, policy)
    publisher["exact_release"](folder, raw, meta, policy)
    return raw, meta, folder / name


def unpack(stream, folder):
    header = stream.read(4)
    size = int.from_bytes(header, "big")
    if len(header) != 4 or not 0 < size <= 16384:
        raise ValueError("Invalid metadata length")
    release_sha = stream.read(40).decode("ascii")
    if not re.fullmatch(r"[0-9a-f]{40}", release_sha):
        raise ValueError("Invalid release SHA framing")
    raw = stream.read(size)
    if len(raw) != size:
        raise ValueError("Truncated metadata")
    meta = publisher["load"](raw)
    name = publisher["validate"](meta, policy)
    (folder / MANIFEST).write_bytes(raw)
    remaining = meta["bytes"]
    with (folder / name).open("xb") as output:
        while remaining:
            block = stream.read(min(remaining, 1024 * 1024))
            if not block:
                raise ValueError("Truncated APK")
            output.write(block)
            remaining -= len(block)
    if stream.read(1):
        raise ValueError("Unexpected trailing bytes")
    return (*inspect_bundle(folder), release_sha)


def receive():
    # Installed root-owned, invoked with no arguments via sudo. Never execute
    # scripts supplied by the uploader or accept a remote filesystem path.
    with tempfile.TemporaryDirectory(dir="/var/tmp") as tmp:
        folder = Path(tmp)
        raw, meta, apk, release_sha = unpack(sys.stdin.buffer, folder)
        apk.chmod(0o644)
        folder.chmod(0o711)
        try:
            def check(*args):
                return subprocess.check_output(
                    ["/usr/sbin/runuser", "-u", "nobody", "--", *args, str(apk)],
                    stdin=subprocess.DEVNULL, text=True, timeout=90, cwd="/",
                    env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"})
            signatures = check("/usr/bin/apksigner", "verify", "--print-certs")
            pins = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([a-fA-F0-9]+)$",
                              signatures, re.M)
            if [pin.lower() for pin in pins] != [policy["signerSha256"]]:
                raise ValueError("Untrusted Android signer")
            badging = check("/usr/bin/aapt", "dump", "badging")
            expected = (f"package: name='{policy['package']}' versionCode='{meta['version_code']}' "
                        f"versionName='{meta['version']}'")
            if not badging.startswith(expected):
                raise ValueError("APK identity/version mismatch")
        finally:
            folder.chmod(0o700)
        subprocess.run(["/usr/bin/python3", "-I", str(HERE / "publish-android.py"),
                        "--mode", "Publish", "--bundle", tmp,
                        "--candidate-sha256", hashlib.sha256(raw).hexdigest(),
                        "--release-sha", release_sha], check=True)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        raise ValueError("Unexpected update redirect")


def readback(raw, meta):
    opener = urllib.request.build_opener(NoRedirect)
    for url in (ORIGIN + "android/" + MANIFEST,
                ORIGIN + "android/releases/" + meta["version"] + "/" + MANIFEST,
                meta["url"]):
        with opener.open(url, timeout=90) as response:
            if url == meta["url"]:
                data = response.read(meta["bytes"] + 1)
                if len(data) != meta["bytes"] or hashlib.sha256(data).hexdigest() != meta["sha256"]:
                    raise ValueError("Public APK mismatch")
            elif response.read(len(raw) + 1) != raw:
                raise ValueError("Public manifest mismatch")


def send(folder):
    raw, meta, apk = inspect_bundle(folder)
    host = os.environ["FLINT_PUBLISH_HOST"]
    release_sha = os.environ.get("FLINT_RELEASE_SHA", "")
    if not re.fullmatch(r"[0-9a-f]{40}", release_sha):
        raise ValueError("FLINT_RELEASE_SHA is required")
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9.-]*", host):
        raise ValueError("Invalid server name")
    with tempfile.TemporaryDirectory() as tmp:
        key, hosts = Path(tmp) / "key", Path(tmp) / "hosts"
        for path, variable in [(key, "FLINT_ANDROID_SSH_KEY"), (hosts, "FLINT_PUBLISH_KNOWN_HOSTS")]:
            path.write_text(os.environ.pop(variable).strip() + "\n")
            path.chmod(0o600)
        subprocess.run(["ssh", "-F", "/dev/null", "-T", "-i", str(key),
                        "-oIdentitiesOnly=yes", "-oBatchMode=yes", "-oStrictHostKeyChecking=yes",
                        "-oGlobalKnownHostsFile=/dev/null", f"-oUserKnownHostsFile={hosts}",
                        "flint-android@" + host, "publish-android"],
                        input=len(raw).to_bytes(4, "big") + release_sha.encode("ascii") + raw + apk.read_bytes(),
                       check=True, timeout=600)
    readback(raw, meta)
    print("Verified public Android update", meta["version"])


if __name__ == "__main__":
    if len(sys.argv) == 1 and os.geteuid() == 0:
        receive()
    elif len(sys.argv) == 3 and sys.argv[1] == "send":
        send(Path(sys.argv[2]).resolve())
    else:
        raise SystemExit("Expected send BUNDLE or installed receiver without arguments")
