"""Build the Flint pacman artifact from an owned staged runtime.

Run as an unprivileged user in the Arch build container; never changes host
ownership, contacts a feed, signs metadata, or runs a graphical application.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]

def digest(path):
    state = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            state.update(block)
    return state.hexdigest()

def main():
    started = time.perf_counter()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    variants = parser.add_mutually_exclusive_group()
    variants.add_argument("--legacy-updater", action="store_true", help="Build the transition payload accepted by pre-Flint signed helpers")
    variants.add_argument("--with-updater-bridge", action="store_true", help="Prepare shared inputs once and build both regular and transition packages")
    parser.add_argument("--dry-run", action="store_true", help="Read version/plan only; no staging, build or output writes")
    args = parser.parse_args()
    identity = json.loads((args.input / "build-identity.json").read_text())
    version = identity["application"]["version"]
    if version != identity["helper"]["version"] or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Actual staged versions differ or are invalid")
    if args.output.exists():
        raise SystemExit("Package output must be new")
    selected = [False, True] if args.with_updater_bridge else [args.legacy_updater]
    if args.dry_run:
        print(json.dumps({"version": version, "packages": ["orbitchat-rust" if legacy else "flint-chat" for legacy in selected],
                          "output": str(args.output), "executed": False}))
        return
    args.output.mkdir(parents=True)
    artifacts = []
    with tempfile.TemporaryDirectory(prefix="screenshare-package-") as temporary:
        stage = Path(temporary)
        names = ["orbitchat-rust", "orbitchat-update", "build-identity.json", "screenshare.desktop", "LICENSE", "THIRD-PARTY-NOTICES.md"]
        for name in names:
            shutil.copy2(args.input / name, stage / name)
        with tarfile.open(stage / "licenses.tar", "w") as archive:
            archive.add(args.input / "licenses", arcname="licenses")
        names.append("licenses.tar")
        with tarfile.open(stage / "icons.tar", "w") as archive:
            for size in (16, 32, 48, 64, 128, 256, 512):
                archive.add(ROOT / "assets" / "icons" / str(size) / "flint.png", arcname=f"hicolor/{size}x{size}/apps/flint.png")
            archive.add(ROOT / "assets" / "flint.svg", arcname="hicolor/scalable/apps/flint.svg")
        # These are owned temporary copies, never hardlinks to user input/cache.
        hashes = {name: digest(stage / name) for name in [*names, "icons.tar"]}
        for legacy in selected:
            variant_names = names if legacy else [*names, "icons.tar"]
            variant = stage / ('bridge' if legacy else 'regular')
            variant.mkdir()
            for name in variant_names:
                if name == 'screenshare.desktop':
                    shutil.copy2(stage / name, variant / name)
                else:
                    os.link(stage / name, variant / name)
            if legacy:
                desktop = variant / 'screenshare.desktop'
                # Old signed helpers reject hicolor paths. Keep the bridge on a
                # system icon until it migrates to the regular Flint package.
                desktop.write_text(desktop.read_text().replace("Exec=/usr/bin/flint", "Exec=/usr/bin/orbitchat-rust").replace("Exec=flint", "Exec=orbitchat-rust").replace("TryExec=flint", "TryExec=orbitchat-rust").replace("Icon=flint", "Icon=applications-internet"))
            template_name = "PKGBUILD.updater-bridge" if legacy else "PKGBUILD"
            template = (ROOT / "packaging" / template_name).read_text()
            template = re.sub(r"(?m)^pkgver=.*$", "pkgver=" + version, template)
            variant_hashes = dict(hashes, **{'screenshare.desktop': digest(variant / 'screenshare.desktop')})
            checksums = "sha256sums=(" + " ".join("'" + variant_hashes[name] + "'" for name in variant_names) + ")"
            (variant / "PKGBUILD").write_text(template.replace("sha256sums=()", checksums))
            subprocess.run(["makepkg", "--noconfirm", "--nodeps"], cwd=variant, check=True)
            package_name = "orbitchat-rust" if legacy else "flint-chat"
            packages = list(variant.glob(package_name + "-*.pkg.tar.zst"))
            if len(packages) != 1:
                raise SystemExit("Expected exactly one native package")
            artifact = args.output / packages[0].name
            # Exclusive output: never overwrite an artifact introduced concurrently.
            with packages[0].open('rb') as incoming, artifact.open('xb') as outgoing:
                shutil.copyfileobj(incoming, outgoing)
            artifacts.append({"artifact": str(artifact), "version": version, "bytes": artifact.stat().st_size, "sha256": digest(artifact)})
    result = {"artifacts": artifacts} if args.with_updater_bridge else artifacts[0]
    result['seconds'] = round(time.perf_counter() - started, 3)
    print(json.dumps(result))

if __name__ == "__main__":
    main()
