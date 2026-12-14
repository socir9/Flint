"""Stage ScreenShare and produce the legacy-compatible owned Windows ZIP.

Sign the staged executables before zip-windows. Signed release-tool validation
is mandatory before publishing; this packager makes no signing/trust claim.
"""
import argparse
import hashlib
import json
import os
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]

def digest(path):
    with path.open("rb") as file:
        state = hashlib.sha256()
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            state.update(chunk)
        return state.hexdigest()

def files(root):
    if root.is_symlink() or (getattr(root.lstat(), "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400)) or not root.is_dir():
        raise ValueError("Package input must be an ordinary directory")
    result = []
    for path in sorted(root.rglob("*")):
        if path.is_symlink() or (getattr(path.lstat(), "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400)):
            raise ValueError("Package must not contain links or junctions")
        if path.is_file():
            result.append(path)
        elif not path.is_dir():
            raise ValueError("Package contains a non-file entry")
    return result

def identity_check(value):
    app, helper = value["application"], value["helper"]
    if app["name"] != "OrbitChat" or helper["name"] != "OrbitChat native updater":
        raise ValueError("Legacy updater build identity is incompatible")
    for key in ("version", "runtime", "javascript_runtime", "update_profile", "update_trust_identity"):
        if app.get(key) != helper.get(key):
            raise ValueError("Application/helper release identities differ")
    if app["runtime"] != "Rust" or app["javascript_runtime"] is not False:
        raise ValueError("Package must contain the native Rust client")
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", app["version"]):
        raise ValueError("Package version must be canonical SemVer")
    if app.get("update_profile") not in ("fixture", "production", "private-self-signed") or not re.fullmatch(r"[0-9a-f]{64}", app.get("update_trust_identity", "")):
        raise ValueError("Compiled update trust identity is invalid")
    return app["version"]

def build_info(binary):
    environment = os.environ.copy()
    environment["DISABLE_TELEMETRY"] = "1"
    for key in ("SIGNING_CERTIFICATE_PFX_BASE64", "SIGNING_CERTIFICATE_PASSWORD", "ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64"):
        environment.pop(key, None)
    completed = subprocess.run([str(binary.resolve()), "--build-info"], env=environment, check=True, capture_output=True, timeout=30)
    if len(completed.stdout) > 65536:
        raise ValueError("Build identity exceeds its bound")
    return json.loads(completed.stdout)

def dependency_notices(folder, packages, archive=None):
    inventory = []
    seen = set()
    for package in packages:
        source = Path(package["manifest_path"]).parent
        name = package["name"] + "-" + package["version"]
        if name in seen:
            raise ValueError("Duplicate dependency notice directory")
        seen.add(name)
        candidates = [p for p in source.iterdir() if p.is_file() and p.name.lower().startswith(("license", "copying", "notice", "copyright"))]
        candidates += [p for p in (source / "LICENSES").glob("*") if p.is_file()]
        declared = package.get("license_file")
        if declared:
            path = Path(declared)
            if not path.is_absolute():
                path = source / path
            if path.is_file():
                candidates.append(path)
        # A declared license file can also match the filename scan.
        notices = {file.name: file for file in candidates}
        if archive is None:
            (folder / name).mkdir()
        for filename, file in sorted(notices.items()):
            if archive is None:
                shutil.copy2(file, folder / name / filename)
            else:
                archive.write(file, name + "/" + filename)
        inventory.append({"name":package["name"], "version":package["version"], "license":package.get("license"), "files":sorted(notices)})
    (folder / "inventory.json").write_text(json.dumps(inventory, indent=2), encoding="utf-8")

def notices(stage, manifest, *, windows):
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--manifest-path", str(manifest), "--locked", "--format-version=1"], text=True, encoding="utf-8"))
    folder = stage / "licenses"
    folder.mkdir(exist_ok=True)
    if windows:
        # The updater can verify and sync one file instead of thousands of small files.
        with zipfile.ZipFile(folder / "dependencies.zip", "x", zipfile.ZIP_DEFLATED, strict_timestamps=False) as archive:
            dependency_notices(folder, metadata["packages"], archive)
    else:
        dependency_notices(folder, metadata["packages"])
    ui_notices = stage / "licenses/ui"
    ui_notices.mkdir()
    shutil.copy2(ROOT / "ui/emoji-LICENSE.txt", ui_notices / "emoji-catalog-LICENSE.txt")
    shutil.copy2(ROOT / "ui/fonts/LICENSE.txt", ui_notices / "emoji-fonts-LICENSE.txt")
    shutil.copy2(ROOT / "ui/fonts/NotoEmoji-OFL.txt", ui_notices / "NotoEmoji-OFL.txt")
    shutil.copy2(ROOT / "ui/fonts/Inter-LICENSE.txt", ui_notices / "Inter-OFL.txt")
    shutil.copy2(ROOT / "ui/fonts/NotoEmoji-provenance.json", ui_notices / "NotoEmoji-provenance.json")
    shutil.copy2(ROOT.parent / "LICENSE", stage / "LICENSE")
    shutil.copy2(ROOT / "packaging/THIRD-PARTY-NOTICES.md", stage / "THIRD-PARTY-NOTICES.md")

def bundle_runtime(runtime_directory, output):
    media = {"ffmpeg.exe", "ffplay.exe", "ffprobe.exe"}
    bundled_media = False
    for file in files(runtime_directory):
        relative = file.relative_to(runtime_directory)
        if file.suffix.lower() != ".dll" and file.name.lower() not in media:
            continue
        # Tool resolution uses exact adjacent filenames; DLL plugin subtrees
        # retain their reviewed relative layout.
        destination = output / (file.name.lower() if file.name.lower() in media else relative)
        if destination.exists():
            raise ValueError("Runtime dependency overlaps a staged entry")
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(file, destination)
        bundled_media |= file.name.lower() in media
    if bundled_media:
        license = runtime_directory.parent / "LICENSE"
        if not license.is_file() or license.is_symlink():
            raise ValueError("Bundled FFmpeg requires its actual upstream LICENSE")
        notices = output / "licenses/ffmpeg"; notices.mkdir(parents=True)
        shutil.copy2(license, notices / "upstream-LICENSE")
        candidates = [(runtime_directory.parent / "README.txt", "README.txt")]
        if len(runtime_directory.parents) >= 3:
            legal = runtime_directory.parents[2] / "legal"
            candidates += [(legal / "LICENSE.txt", "distribution-LICENSE.txt"), (legal / "VERIFICATION.txt", "VERIFICATION.txt")]
        for source, name in candidates:
            if source.is_file() and not source.is_symlink():
                shutil.copy2(source, notices / name)

def stage_runtime(binary, helper, output, manifest, runtime_directory=None, windows=True):
    if output.exists():
        raise ValueError("Staging output must be new; existing work is preserved")
    output.mkdir(parents=True)
    app_name = "orbitchat.exe" if windows else "orbitchat-rust"
    helper_name = "orbitchat-update.exe" if windows else "orbitchat-update"
    shutil.copy2(binary, output / app_name)
    os.link(output / app_name, output / ("ScreenShare.exe" if windows else "screenshare"))
    if windows:
        os.link(output / app_name, output / "Flint.exe")
    shutil.copy2(helper, output / helper_name)
    if runtime_directory:
        for directory in runtime_directory:
            bundle_runtime(directory, output)
    # Query the compatibility entrypoint required by already-installed helpers.
    identity = {"application":build_info(output / app_name), "helper":build_info(output / helper_name)}
    version = identity_check(identity)
    (output / "build-identity.json").write_text(json.dumps(identity, indent=2), encoding="utf-8")
    notices(output, manifest, windows=windows)
    for asset in ("ring.mp3", "busy.mp3", "notification-sound.mp3"):
        if (ROOT / asset).is_file():
            shutil.copy2(ROOT / asset, output / asset)
    if not windows:
        shutil.copy2(ROOT / "packaging/screenshare.desktop", output / "screenshare.desktop")
    print(json.dumps({"status":"staged", "version":version, "directory":str(output), "signing":"NOT RUN"}))

def zip_windows(stage, output):
    if output.is_relative_to(stage):
        raise ValueError("Archive output must remain outside its runtime input")
    if output.exists():
        raise ValueError("Artifact output already exists; historical releases are preserved")
    version = identity_check(json.loads((stage / "build-identity.json").read_text(encoding="utf-8")))
    for name in ("orbitchat.exe", "ScreenShare.exe", "Flint.exe", "orbitchat-update.exe"):
        if not (stage / name).is_file():
            raise ValueError("Required native entrypoint is missing")
    if digest(stage / "orbitchat.exe") != digest(stage / "ScreenShare.exe"):
        raise ValueError("ScreenShare and compatibility entrypoint must contain identical signed bytes")
    if digest(stage / "orbitchat.exe") != digest(stage / "Flint.exe"):
        raise ValueError("Flint and compatibility entrypoint must contain identical signed bytes")
    entries = [{"path":p.relative_to(stage).as_posix(), "size":p.stat().st_size, "sha256":digest(p), "executable":False} for p in files(stage) if p != stage / "native-install.json"]
    marker = {"schema":1,"name":"OrbitChat","runtime":"Rust","version":version,"files":entries}
    (stage / "native-install.json").write_text(json.dumps(marker, indent=2), encoding="utf-8")
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("xb") as destination:
        with zipfile.ZipFile(destination, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as archive:
            for file in files(stage):
                archive.write(file, file.relative_to(stage).as_posix())
    print(json.dumps({"artifact":str(output),"version":version,"sha256":digest(output),"bytes":output.stat().st_size,"signing":"Validate with signed release authority before publishing"}))

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for command in ("stage-windows", "stage-arch"):
        stage = commands.add_parser(command)
        stage.add_argument("--binary", type=Path, required=True)
        stage.add_argument("--helper", type=Path, required=True)
        stage.add_argument("--output", type=Path, required=True)
        stage.add_argument("--cargo-manifest", type=Path, default=ROOT / "Cargo.toml")
        stage.add_argument("--runtime-directory", type=Path, action="append", help="Reviewed DLL/media-tools directory; may repeat")
    zip_parser = commands.add_parser("zip-windows")
    zip_parser.add_argument("--input", type=Path, required=True)
    zip_parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "zip-windows":
        zip_windows(args.input.absolute(), args.output.absolute())
    else:
        stage_runtime(args.binary, args.helper, args.output.resolve(), args.cargo_manifest, args.runtime_directory, windows=args.command == "stage-windows")

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        raise SystemExit(str(error))
