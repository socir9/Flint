"""Build the Flint pacman artifact from an owned staged runtime.

Run as an unprivileged user in the Arch build container; never changes host
ownership, contacts a feed, signs metadata, or runs a graphical application.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--legacy-updater", action="store_true", help="Build the transition payload accepted by pre-Flint signed helpers")
    args = parser.parse_args()
    identity = json.loads((args.input / "build-identity.json").read_text())
    version = identity["application"]["version"]
    if version != identity["helper"]["version"] or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Actual staged versions differ or are invalid")
    if args.output.exists():
        raise SystemExit("Package output must be new")
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="screenshare-package-") as temporary:
        stage = Path(temporary)
        names = ["orbitchat-rust", "orbitchat-update", "build-identity.json", "screenshare.desktop", "LICENSE", "THIRD-PARTY-NOTICES.md"]
        for name in names:
            shutil.copy2(args.input / name, stage / name)
        if args.legacy_updater:
            desktop = stage / "screenshare.desktop"
            desktop.write_text(desktop.read_text().replace("Exec=/usr/bin/flint", "Exec=/usr/bin/orbitchat-rust").replace("Exec=flint", "Exec=orbitchat-rust").replace("TryExec=flint", "TryExec=orbitchat-rust"))
        with tarfile.open(stage / "licenses.tar", "w") as archive:
            archive.add(args.input / "licenses", arcname="licenses")
        names.append("licenses.tar")
        template_name = "PKGBUILD.updater-bridge" if args.legacy_updater else "PKGBUILD"
        template = (ROOT / "packaging" / template_name).read_text()
        template = re.sub(r"(?m)^pkgver=.*$", "pkgver=" + version, template)
        checksums = "sha256sums=(" + " ".join("'" + hashlib.sha256((stage / name).read_bytes()).hexdigest() + "'" for name in names) + ")"
        (stage / "PKGBUILD").write_text(template.replace("sha256sums=()", checksums))
        subprocess.run(["makepkg", "--noconfirm", "--nodeps"], cwd=stage, check=True)
        package_name = "orbitchat-rust" if args.legacy_updater else "flint-chat"
        packages = list(stage.glob(package_name + "-*.pkg.tar.zst"))
        if len(packages) != 1:
            raise SystemExit("Expected exactly one native package")
        artifact = args.output / packages[0].name
        shutil.copy2(packages[0], artifact)
        print(json.dumps({"artifact":str(artifact), "version":version, "bytes":artifact.stat().st_size, "sha256":hashlib.sha256(artifact.read_bytes()).hexdigest()}))

if __name__ == "__main__":
    main()
