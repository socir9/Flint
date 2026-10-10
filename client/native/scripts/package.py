"""Package built binaries and dependency notices without accessing user data."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
import importlib.util

parser = argparse.ArgumentParser()
parser.add_argument("platform", choices=["windows", "arch"])
parser.add_argument("--profile", choices=["debug", "release"], default="release")
parser.add_argument("--output", type=Path, help="New controlled native/artifacts output directory")
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
os.chdir(root)
output = (args.output.resolve() if args.output else root / "artifacts/distribution" / args.platform)
if not output.resolve().is_relative_to((root / "artifacts").resolve()):
    raise SystemExit("Package output must remain in native/artifacts")
output.mkdir(parents=True, exist_ok=True)
binary = Path(os.environ.get("CARGO_TARGET_DIR", root / "target")) / args.profile / ("orbitchat.exe" if args.platform == "windows" else "orbitchat")
if not binary.is_file():
    raise SystemExit("Build the release binary before packaging")
helper = binary.with_name("orbitchat-update.exe" if args.platform == "windows" else "orbitchat-update")
if not helper.is_file():
    raise SystemExit("Build the independent native updater before packaging (cargo build --workspace --release --locked)")
query_env = os.environ.copy()
if args.platform == "windows":
    query_sdk = Path(os.environ.get('ORBITCHAT_GSTREAMER_SDK', root.parents[1]/'.tmp/native-deps/gstreamer'))
    query_redist = Path(os.environ.get('ORBITCHAT_VC_REDIST', 'C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Redist/MSVC/14.44.35112/x64/Microsoft.VC143.CRT'))
    query_env['PATH'] = str(query_sdk/'bin') + os.pathsep + str(query_redist) + os.pathsep + query_env.get('PATH', '')
identity = json.loads(subprocess.check_output([str(binary), "--build-info"], text=True, env=query_env))
helper_identity = json.loads(subprocess.check_output([str(helper), "--build-info"], text=True, env=query_env))
if (identity.get("name") != "OrbitChat" or identity.get("runtime") != "Rust" or
        identity.get("javascript_runtime") is not False or not isinstance(identity.get("version"), str) or
        helper_identity.get("name") != "OrbitChat native updater" or helper_identity.get("runtime") != "Rust" or
        helper_identity.get("version") != identity["version"] or
        helper_identity.get("update_profile") != identity.get("update_profile") or
        helper_identity.get("update_trust_identity") != identity.get("update_trust_identity")):
    raise SystemExit("Actual native application/helper release identities do not match")
version = identity["version"]
if not re.fullmatch(r'(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?', version):
    raise SystemExit("Actual native release version is invalid")
metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version=1"], text=True, encoding="utf-8"))
with tempfile.TemporaryDirectory(prefix="orbitchat-package-") as temporary:
    stage = Path(temporary)
    shutil.copy2(binary, stage / binary.name)
    shutil.copy2(helper, stage / helper.name)
    (stage / 'build-identity.json').write_text(json.dumps({'application': identity, 'helper': helper_identity}, indent=2), encoding='utf-8')
    shutil.copy2(root.parents[1] / "LICENSE", stage / "LICENSE")
    shutil.copy2(root / "packaging/THIRD-PARTY-NOTICES.md", stage / "THIRD-PARTY-NOTICES.md")
    inventory = []
    license_root = stage / "licenses"
    license_root.mkdir()
    for package in metadata["packages"]:
        if package["name"] == "orbitchat":
            continue
        source = Path(package["manifest_path"]).parent
        files = [p for p in source.iterdir() if p.is_file() and p.name.lower().startswith(("license", "copying", "notice", "copyright"))]
        files += [p for p in (source / "LICENSES").glob("*") if p.is_file()]
        if package["name"] in {"orbitchat-update-core", "orbitchat-update", "orbitchat-release"}:
            files.append(root.parents[1] / "LICENSE")
        destination = license_root / (package["name"] + "-" + package["version"])
        destination.mkdir()
        for file in files:
            shutil.copy2(file, destination / file.name)
        inventory.append({"name": package["name"], "version": package["version"], "license": package.get("license"), "files": sorted(p.name for p in destination.iterdir())})
    for font in ["Inter", "NotoColorEmoji", "NotoEmoji", "NotoSansJP"]:
        font_license = license_root / font
        font_license.mkdir()
        shutil.copy2(root / f"assets/fonts/{font}-OFL.txt", font_license / "OFL.txt")
        shutil.copy2(root / f"assets/fonts/{font}-source.json", font_license / "source.json")
        source = json.loads((font_license / "source.json").read_text())
        inventory.append({"name": font, "version": "git-" + source["upstream_commit"],
                          "license": "OFL-1.1", "files": ["OFL.txt", "source.json"]})
    emoji_license=license_root/'NotoEmojiArtwork';emoji_license.mkdir()
    for name in ['NOTICE','LICENSE-APACHE-2.0.txt','LICENSE-UNICODE.txt','catalog.json']:
        shutil.copy2(root/'assets/emoji'/name,emoji_license/name)
    emoji_source=json.loads((emoji_license/'catalog.json').read_text(encoding='utf-8'))
    inventory.append({'name':'NotoEmojiArtwork','version':'git-'+emoji_source['noto_revision'],
                      'license':'Apache-2.0 AND Unicode-3.0','files':sorted(p.name for p in emoji_license.iterdir())})
    sounds=license_root/'OrbitChatSounds';sounds.mkdir()
    for file in sorted((root/'assets/sounds').iterdir()):
        if file.suffix in {'.json','.md','.txt'}:shutil.copy2(file,sounds/file.name)
    (license_root / "inventory.json").write_text(json.dumps(inventory, indent=2), encoding="utf-8")
    webrtc_notices=list(binary.parents[1].glob('**/out/livekit_webrtc/**/LICENSE.md'))
    if not webrtc_notices:raise SystemExit('Resolved libwebrtc third-party license bundle is required')
    native_licenses=license_root/'libwebrtc-native';native_licenses.mkdir()
    shutil.copy2(webrtc_notices[0],native_licenses/'LICENSE.md')
    if args.platform == "windows":
        sdk=Path(os.environ.get('ORBITCHAT_GSTREAMER_SDK',root.parents[1]/'.tmp/native-deps/gstreamer'))
        redist=Path(os.environ.get('ORBITCHAT_VC_REDIST','C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Redist/MSVC/14.44.35112/x64/Microsoft.VC143.CRT'))
        spec=importlib.util.spec_from_file_location('package_media',root/'scripts/package-media-windows.py');media=importlib.util.module_from_spec(spec);spec.loader.exec_module(media)
        dlls,plugins=media.bundle(stage,sdk,redist)
        owned_files=[{"path":file.relative_to(stage).as_posix(),"size":file.stat().st_size,
                      "sha256":hashlib.sha256(file.read_bytes()).hexdigest(),"executable":False}
                     for file in sorted(stage.rglob("*")) if file.is_file()]
        (stage/"native-install.json").write_text(json.dumps({"schema":1,"name":"OrbitChat","runtime":"Rust",
                                                          "version":version,"files":owned_files},indent=2),encoding="utf-8")
        artifact = output / f"OrbitChat-Rust-{version}-native-runtime-windows-x86_64.zip"
        pending = artifact.with_suffix(".zip.tmp")
        with zipfile.ZipFile(pending, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as archive:
            for file in stage.rglob("*"):
                if file.is_file():
                    archive.write(file, str(file.relative_to(stage)))
        pending.replace(artifact)
    else:
        shutil.copy2(root / "packaging/orbitchat-rust.desktop", stage / "orbitchat-rust.desktop")
        with tarfile.open(stage / "licenses.tar", "w") as archive:
            archive.add(license_root, arcname="licenses")
        inputs = ["orbitchat", "orbitchat-update", "build-identity.json", "orbitchat-rust.desktop", "LICENSE", "THIRD-PARTY-NOTICES.md", "licenses.tar"]
        checksums = "sha256sums=(" + " ".join("'" + hashlib.sha256((stage / name).read_bytes()).hexdigest() + "'" for name in inputs) + ")"
        template = (root / "packaging/PKGBUILD").read_text()
        template, version_fields = re.subn(r"(?m)^pkgver=[^\r\n]*", "pkgver=" + version, template)
        if version_fields != 1:
            raise SystemExit("Expected exactly one Arch package version assignment")
        (stage / "PKGBUILD").write_text(template.replace("sha256sums=()", checksums), encoding="utf-8")
        # This temporary directory is the sole package staging directory; no repo or host ownership changes.
        subprocess.run(["chown", "-R", "nobody:nobody", str(stage)], check=True)
        stage.chmod(0o755)
        subprocess.run(["runuser", "-u", "nobody", "--", "makepkg", "--noconfirm", "--nodeps"], cwd=stage, check=True)
        packages = list(stage.glob("orbitchat-rust-*.pkg.tar.zst"))
        if len(packages) != 1:
            raise SystemExit("Expected exactly one built Arch package")
        artifact = output / packages[0].name
        shutil.copy2(packages[0], artifact)
    digest = hashlib.sha256(artifact.read_bytes()).hexdigest()
    (output / "SHA256SUMS.txt").write_text(f"{digest}  {artifact.name}\n", encoding="utf-8")
    print(json.dumps({"artifact":str(artifact),"sha256":digest,"bytes":artifact.stat().st_size,"dependency_notices":len(inventory)}))
