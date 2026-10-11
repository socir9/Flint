"""Build an Inno installer from an already signed canonical native ZIP.

The ZIP stays the updater distribution. This credential-free wrapper reads only
public trust, verifies signatures with the canonical Rust authority, and delegates
the two installer signing purposes to the existing isolated PowerShell signer.
"""
import argparse
import hashlib
import io
import importlib.util
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

NATIVE = Path(__file__).resolve().parents[1]
REPOSITORY = NATIVE.parent
# The current helper uses static CRT and runs from one verified PE.
BOOTSTRAP = ("orbitchat-update.exe",)
COMPILER_VERSION = "6.2.2"
COMPILER_PUBLISHER = "Open Source Developer, Martijn Laan"
COMPILER_THUMBPRINT = "D08557D0054C36122483EB0EFC58D1B47D72630C"
COMPILER_SHA256 = "29856cf82d9a993afd7da8f99fb89f24d65ce3271c5b042cf387257c8fd7660f"
VERSION = re.compile(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\Z")


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(data):
    return hashlib.sha256(data).hexdigest()


def strict_json(data):
    def object_pairs(pairs):
        value = {}
        for name, item in pairs:
            if name in value:
                raise ValueError("Duplicate JSON fields are not a supported installer input")
            value[name] = item
        return value
    return json.loads(data, object_pairs_hook=object_pairs)


def public_configuration(trust):
    if not isinstance(trust, dict) or set(trust) - {"profile", "source", "keys", "windowsPublisher"}:
        raise ValueError("Unsupported public trust configuration")
    if trust.get("profile") not in {"production", "private-self-signed"}:
        raise ValueError("Installer requires a production or private-self-signed release")
    policy = trust.get("windowsPublisher", {})
    if (set(policy) != {"name", "thumbprints", "requireTimestamp"}
            or not isinstance(policy.get("name"), str) or not policy["name"]
            or policy["name"].strip() != policy["name"] or len(policy["name"]) > 256
            or any(ord(character) < 32 for character in policy["name"])
            or type(policy.get("requireTimestamp")) is not bool
            or (trust["profile"] == "production" and not policy["requireTimestamp"])
            or not isinstance(policy.get("thumbprints"), list) or not 1 <= len(policy["thumbprints"]) <= 8
            or any(not isinstance(thumb, str) or not re.fullmatch(r"[A-Fa-f0-9]{40}", thumb) for thumb in policy["thumbprints"])):
        raise ValueError("Incomplete exact Windows publisher policy")
    result = json.loads(json.dumps(trust))
    result["windowsPublisher"]["thumbprints"] = sorted({thumb.upper() for thumb in policy["thumbprints"]})
    return result


def inspect_package(package, trust, require_installer_lifecycle=True):
    configuration = public_configuration(trust)
    repack = load_module("installer_repack", NATIVE / "scripts/repack-signed-windows.py")
    files, marker, _ = repack.load_payload(package)
    if files.get("Flint.exe") != files["orbitchat.exe"]:
        raise ValueError("Installer requires the exact signed Flint application entrypoint")
    marker = strict_json(files["native-install.json"])
    if set(marker) != {"schema", "name", "runtime", "version", "files"} or any(
            set(entry) != {"path", "size", "sha256", "executable"}
            or entry["sha256"] != entry["sha256"].lower() for entry in marker["files"]):
        raise ValueError("Unsupported native marker fields or hash representation")
    if any(not name.isascii() for name in files):
        raise ValueError("Native installer paths must match the ASCII managed namespace")
    version = marker["version"]
    if not VERSION.fullmatch(version) or len(version) > 64:
        raise ValueError("Installer requires a canonical major.minor.patch native release version")
    if not set(BOOTSTRAP).issubset(files) or "build-identity.json" not in files:
        raise ValueError("Complete native build identity and helper CRT bootstrap are required")
    identity = strict_json(files["build-identity.json"])
    expected_trust = digest(json.dumps(configuration, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode())
    for field, name in [("application", "OrbitChat"), ("helper", "OrbitChat native updater")]:
        actual = identity.get(field, {})
        if (actual.get("name") != name or actual.get("runtime") != "Rust"
                or actual.get("javascript_runtime") is not False or actual.get("version") != version
                or actual.get("update_profile") != configuration["profile"]
                or actual.get("update_trust_identity") != expected_trust
                or actual.get("update_trust_public") != configuration):
            raise ValueError("Native application/helper version or embedded public trust mismatch")
    if require_installer_lifecycle and identity["helper"].get("installer_lifecycle") is not True:
        raise ValueError("Native helper must declare its implemented installer lifecycle; old payloads are compiler-smoke-only")
    return files, version, identity


def snapshot_package(package):
    # Both the archive receipt and compiler inputs derive from these same bytes,
    # independent of later path replacement while compilation/signing runs.
    with package.open('rb') as source:
        data=source.read(2*1024**3+1)
    if len(data)>2*1024**3:
        raise ValueError('Native installer archive exceeds the package bound')
    return io.BytesIO(data),digest(data)


def reject_redirects(path):
    path = Path(path).absolute()
    if ".." in path.parts:
        raise ValueError("Parent traversal is not a controlled installer path")
    for item in [*reversed(path.parents), path]:
        if item.exists() or item.is_symlink():
            metadata = item.lstat()
            if item.is_symlink() or getattr(metadata, "st_file_attributes", 0) & 0x400:
                raise ValueError("Installer paths must not contain links or reparse points")
    return path


def reserve_output(output, native):
    output = reject_redirects(output)
    artifacts = reject_redirects(Path(native) / "artifacts")
    if output == artifacts or not output.is_relative_to(artifacts):
        raise ValueError("Installer output must be a new directory under native/artifacts")
    if output.exists():
        raise ValueError("Historical installer output must not be overwritten")
    output.mkdir(parents=True, exist_ok=False)
    return output


def png_icon(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n" or len(data) < 24 or data[12:16] != b"IHDR":
        raise ValueError("Existing application icon must be a PNG")
    width, height = struct.unpack(">II", data[16:24])
    if not (1 <= width <= 256 and 1 <= height <= 256):
        raise ValueError("ICO PNG dimensions must fit a standard icon entry")
    return (struct.pack("<HHH", 0, 1, 1)
            + struct.pack("<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(data), 22) + data)


def clean_environment(signing=False):
    environment = {key: value for key, value in os.environ.items()
                   if key not in {"SIGNING_CERTIFICATE_PFX_BASE64", "SIGNING_CERTIFICATE_PASSWORD", "ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64"}}
    if not signing:
        environment.pop("SIGNING_CERTIFICATE_THUMBPRINT", None)
    environment["DISABLE_TELEMETRY"] = "1"
    return environment


def execute(command, *, environment=None, timeout=180, cwd=None):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, encoding="utf-8",
                            errors="replace", timeout=timeout, env=environment or clean_environment(), cwd=cwd)
    if result.returncode:
        raise RuntimeError(f"Command failed ({result.returncode}): {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout


def source_receipt(source_sha=None, allow_dirty=False):
    environment = clean_environment()
    head = execute(["git", "rev-parse", "HEAD"], cwd=REPOSITORY, environment=environment).strip()
    if source_sha is not None and (not re.fullmatch(r"[a-f0-9]{40}", source_sha) or source_sha != head):
        raise ValueError("Installer source SHA must identify current HEAD")
    dirty = execute(["git", "status", "--porcelain"], cwd=REPOSITORY, environment=environment).strip()
    if dirty and not allow_dirty:
        raise ValueError("Final installer source must be clean; --allow-dirty-source labels only a preparation probe")
    inputs = [NATIVE / "packaging/windows-installer.iss", Path(__file__),
              NATIVE / "scripts/installer-sign-callback.py", NATIVE / "scripts/windows-authenticode-sign.ps1",
              NATIVE / "scripts/repack-signed-windows.py", NATIVE / "assets/flint-installer.png"]
    return {"schema": 1, "kind": "installer-source", "source": "local-process", "source_sha": head,
            "clean": not bool(dirty), "preparation_only": bool(dirty),
            "inputs": {path.relative_to(REPOSITORY).as_posix(): digest(path.read_bytes()) for path in inputs}}


def verify_source_inputs(receipt):
    for name, expected in receipt["inputs"].items():
        if digest((REPOSITORY / name).read_bytes()) != expected:
            raise ValueError("Installer source changed during compilation; do not claim this receipt")


def export_installer_files(source, setup_source, uninstaller_source, setup, uninstaller):
    # Failed provenance validation must not expose runnable release filenames.
    verify_source_inputs(source)
    shutil.copyfile(setup_source,setup)
    shutil.copyfile(uninstaller_source,uninstaller)


def save_source_receipt(path, receipt):
    with path.open("x", encoding="utf-8") as output:
        output.write(json.dumps(receipt, indent=2) + "\n")
    return digest(path.read_bytes())


def verify_windows_file(path, public_trust, authority_tool):
    return json.loads(execute([authority_tool, "verify-windows-file", "--config", public_trust, "--file", path]))


def compiler_receipt(compiler):
    compiler = reject_redirects(compiler).resolve()
    if not compiler.is_file() or compiler.name.lower() != "iscc.exe":
        raise ValueError("Use the existing pinned Inno Setup command-line compiler")
    # Public vendor trust is separate from OrbitChat's exact release policy.
    script = ("$ErrorActionPreference='Stop'; $env:PSModulePath=Join-Path $PSHOME 'Modules'; $p=$env:ORBITCHAT_INSTALLER_COMPILER; "
              "$s=Get-AuthenticodeSignature -LiteralPath $p; "
              "if($s.Status -ne 'Valid' -or $s.SignerCertificate.GetNameInfo('SimpleName',$false) -cne 'Open Source Developer, Martijn Laan' -or $s.SignerCertificate.Thumbprint -cne 'D08557D0054C36122483EB0EFC58D1B47D72630C'){throw 'Inno compiler OS trust failed'}; "
              "@{version=(Get-Item -LiteralPath $p).VersionInfo.ProductVersion; publisher=$s.SignerCertificate.GetNameInfo('SimpleName',$false); "
              "thumbprint=$s.SignerCertificate.Thumbprint;sha256=(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()} | ConvertTo-Json -Compress")
    environment = clean_environment()
    environment["ORBITCHAT_INSTALLER_COMPILER"] = str(compiler)
    shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    environment["PSModulePath"] = str(shell.parent / "Modules")
    receipt = json.loads(execute([shell, "-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script], environment=environment))
    if receipt["sha256"] != COMPILER_SHA256:
        raise ValueError("Compiler version/hash differs from the reviewed Inno 6.2.2 pin")
    # This ISCC PE reports ProductVersion 0.0.0.0; the reviewed distribution
    # version is bound by its exact binary hash rather than invented PE metadata.
    receipt["reviewed_distribution_version"] = COMPILER_VERSION
    return receipt


def iss_string(value):
    if any(character in value for character in ['"', '\r', '\n', '\x00']):
        raise ValueError("Unsafe Inno preprocessor string")
    return '"' + value + '"'


def generate_inputs(stage, files, version, configuration):
    payload = stage / "payload"
    payload.mkdir()
    for name, data in files.items():
        target = payload / name
        target.parent.mkdir(parents=True, exist_ok=True)
        with target.open("xb") as stream:
            stream.write(data)
    icon = stage / "OrbitChat.ico"
    icon.write_bytes(png_icon((NATIVE / "assets/flint-installer.png").read_bytes()))
    policy = configuration["windowsPublisher"]
    definitions = {"NativeVersion": version, "PayloadRoot": str(payload), "InstallerOutput": str(stage / "compiled"),
                   "InstallerCache": str(stage / "signed-cache"), "InstallerIcon": str(icon),
                   "PublisherName": policy["name"], "PublisherMessage": policy["name"].replace("'", "''"),
                   "PublisherThumbprints": ", ".join(policy["thumbprints"])}
    for index, name in enumerate(BOOTSTRAP):
        definitions[f"BootstrapHash{index}"] = digest(files[name])
        definitions[f"BootstrapSize{index}"] = str(len(files[name]))
    include = stage / "installer-inputs.iss"
    include.write_text("\n".join(f"#define {name} {iss_string(value)}" for name, value in definitions.items()) + "\n", encoding="utf-8")
    entries = []
    for name in sorted(files):
        destination = "{app}\\runtime"
        parent = Path(name).parent.as_posix()
        if parent != ".":
            destination += "\\" + parent.replace("/", "\\")
        entries.append(f'Source: "{payload / name}"; DestDir: "{destination}"; Flags: ignoreversion uninsneveruninstall')
    for name in BOOTSTRAP:
        entries.append(f'Source: "{payload / name}"; DestDir: "{{app}}\\uninstall\\lifecycle"; Flags: ignoreversion')
        entries.append(f'Source: "{payload / name}"; Flags: dontcopy')
    entries.append(f'Source: "{icon}"; DestDir: "{{app}}\\uninstall"; Flags: ignoreversion')
    (stage / "payload-files.iss").write_text("\n".join(entries) + "\n", encoding="utf-8")
    with include.open("a", encoding="utf-8") as output:
        output.write(f'#define PayloadEntries {iss_string(str(stage / "payload-files.iss"))}\n')
    return include


def build(args):
    if os.name != "nt":
        raise RuntimeError("Installer building requires Windows OS signature verification")
    if args.compiler_smoke and not args.allow_dirty_source:
        raise ValueError("Compiler smoke requires explicit preparation-only --allow-dirty-source")
    source = source_receipt(args.source_sha, args.allow_dirty_source)
    if args.compiler_smoke:
        source["preparation_only"] = True
        source["compiler_smoke_only"] = True
    public_path = reject_redirects(args.public_trust).resolve()
    public_bytes = public_path.read_bytes()
    if len(public_bytes) > 65536:
        raise ValueError("Public trust exceeds the canonical bounded configuration size")
    configuration = public_configuration(strict_json(public_bytes.decode("utf-8-sig")))
    package = reject_redirects(args.package).resolve()
    package_snapshot, package_checksum = snapshot_package(package)
    files, version, identity = inspect_package(package_snapshot, configuration, not args.compiler_smoke)
    compiler = args.compiler or Path("C:/Program Files (x86)/Inno Setup 6/ISCC.exe")
    compiler_info = compiler_receipt(compiler)
    authority_tool = args.authority_tool or Path(os.environ.get("CARGO_TARGET_DIR", NATIVE / "target")) / "release/orbitchat-release.exe"
    authority_tool = reject_redirects(authority_tool).resolve()
    if not authority_tool.is_file():
        raise ValueError("Build the canonical Rust release authority before packaging")
    output = reserve_output(args.output, NATIVE)
    source_checksum = save_source_receipt(output / "installer-source-receipt.json", source)
    with tempfile.TemporaryDirectory(prefix="orbitchat-installer-build-") as temporary:
        stage = Path(temporary).resolve()
        include = generate_inputs(stage, files, version, configuration)
        public_path = stage / "public-trust.json"
        public_path.write_text(json.dumps(configuration, indent=2) + "\n", encoding="utf-8")
        signatures = {name: verify_windows_file(stage / "payload" / name, public_path, authority_tool)
                      for name in ["orbitchat.exe", "orbitchat-update.exe"]}
        receipts = output / "signing"
        receipts.mkdir()
        context = stage / "signing-context.json"
        context.write_text(json.dumps({"schema": 1, "version": version, "working_directory": str(stage),
                                      "public_trust": str(public_path), "receipts": str(receipts),
                                      "signer": str(NATIVE / "scripts/windows-authenticode-sign.ps1"),
                                      "authority_tool": str(authority_tool)}), encoding="utf-8")
        callback = NATIVE / "scripts/installer-sign-callback.py"
        sign_command = subprocess.list2cmdline([sys.executable, str(callback), "--context", str(context)]).replace('"', '$q') + " --file $f"
        command = [compiler, "/J" + str(include), "/Sorbitchat=" + sign_command, NATIVE / "packaging/windows-installer.iss"]
        try:
            log = execute(command, environment=clean_environment(signing=True), timeout=1200)
        except Exception as error:
            (output / "build-failure.txt").write_text(str(error), encoding="utf-8")
            raise
        (output / "compiler.log").write_text(log, encoding="utf-8")
        setup_name = f"OrbitChat-Setup-{version}-x86_64.exe"
        built = stage / "compiled" / setup_name
        setup_signature = verify_windows_file(built, public_path, authority_tool)
        signing = [json.loads(path.read_text(encoding="utf-8")) for path in receipts.glob("*.json")]
        uninstall_records = [record for record in signing if record["role"] == "uninstaller"]
        if not uninstall_records:
            raise ValueError("Compiler did not sign its uninstaller through the canonical callback")
        setup = output / setup_name
        uninstaller = output / f"OrbitChat-Uninstall-{version}-x86_64.exe"
        uninstaller_source=Path(uninstall_records[-1]["signed_artifact"])
        uninstall_signature = verify_windows_file(uninstaller_source, public_path, authority_tool)
        export_installer_files(source,built,uninstaller_source,setup,uninstaller)
        receipt = {"schema": 1, "kind": "installer-payload", "source": "local-process", "version": version,
                   "profile": configuration["profile"], "preparation_only": source["preparation_only"],
                   "compiler_smoke_only": args.compiler_smoke,
                   "installer_source_receipt_sha256": source_checksum,
                   "payload_archive_sha256": package_checksum, "native_marker_sha256": digest(files["native-install.json"]),
                   "public_trust_sha256": digest(public_path.read_bytes()),
                   "native_build_identity": identity, "payload_executable_signatures": signatures,
                   "compiler": compiler_info, "setup": {"file": setup.name, "sha256": digest(setup.read_bytes()), "signature": setup_signature},
                   "uninstaller": {"file": uninstaller.name, "sha256": digest(uninstaller.read_bytes()), "signature": uninstall_signature},
                   "payload_producer_source_sha": "not asserted by this installer wrapper"}
        (output / "installer-payload-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
        (output / "SHA256SUMS.txt").write_text(f'{digest(setup.read_bytes())}  {setup.name}\n{digest(uninstaller.read_bytes())}  {uninstaller.name}\n', encoding="utf-8")
    print(json.dumps({"status": "installer-built", "version": version, "output": str(output), "preparation_only": source["preparation_only"]}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--public-trust", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--compiler", type=Path)
    parser.add_argument("--authority-tool", type=Path, help="Existing canonical Rust release authority executable")
    parser.add_argument("--source-sha")
    parser.add_argument("--allow-dirty-source", action="store_true", help="Label a preparation probe; prohibited for a final clean receipt")
    parser.add_argument("--compiler-smoke", action="store_true", help="Permit an older signed helper only for labelled compiler proof; never install or ship this output")
    build(parser.parse_args())


if __name__ == "__main__":
    main()
