"""Inno callback: sign one owned compiler output with the canonical CNG signer."""
import argparse
import importlib.util
import json
import os
import shutil
import tempfile
import uuid
from pathlib import Path

spec = importlib.util.spec_from_file_location("installer_builder", Path(__file__).with_name("build-windows-installer.py"))
builder = importlib.util.module_from_spec(spec)
spec.loader.exec_module(builder)


def sign_compiler_file(context_path, file):
    context_path = builder.reject_redirects(context_path).resolve()
    context = json.loads(context_path.read_text(encoding="utf-8"))
    required = {"schema", "version", "working_directory", "public_trust", "receipts", "signer", "authority_tool"}
    if set(context) != required or context["schema"] != 1 or not builder.VERSION.fullmatch(context["version"]):
        raise ValueError("Invalid owned compiler signing context")
    working = builder.reject_redirects(context["working_directory"]).resolve()
    if not context_path.is_relative_to(working):
        raise ValueError("Signing context must remain in its owned compiler directory")
    file = builder.reject_redirects(file).resolve()
    if not file.is_file() or not file.is_relative_to(working):
        raise ValueError("Sign only the current owned compiler output")
    relative = file.relative_to(working)
    compiler_uninstaller_temp = relative.as_posix() == "signed-cache/uninst.e32.tmp"
    if relative.parts[0] not in {"compiled", "signed-cache"} or (file.suffix.lower() not in {".exe", ".e32"} and not compiler_uninstaller_temp):
        raise ValueError("Input is outside the compiler Setup/uninstaller namespace: " + relative.as_posix())
    role = "uninstaller" if file.name.lower().startswith("unins") else "setup"
    if role == "uninstaller" and relative.parts[0] != "signed-cache":
        raise ValueError("Uninstaller signing requires the compiler's owned signed cache")
    if role == "setup" and relative.parts[0] != "compiled":
        raise ValueError("Setup signing requires the compiler's owned output directory")
    original = file.read_bytes()
    if not original.startswith(b"MZ") or not 0 < len(original) <= 512 * 1024**2:
        raise ValueError("Compiler output is not a bounded PE")
    receipts = builder.reject_redirects(context["receipts"]).resolve()
    if not receipts.is_dir():
        raise ValueError("Signing receipts directory must already exist")
    signer = builder.reject_redirects(context["signer"]).resolve()
    if signer != (builder.NATIVE / "scripts/windows-authenticode-sign.ps1").resolve():
        raise ValueError("Installer signing must use the canonical reviewed signer")
    policy = builder.reject_redirects(context["public_trust"]).resolve()
    authority = builder.reject_redirects(context["authority_tool"]).resolve()
    version = context["version"]
    name = f"OrbitChat-{'Setup' if role == 'setup' else 'Uninstall'}-{version}-x86_64.exe"
    identifier = uuid.uuid4().hex
    with tempfile.TemporaryDirectory(prefix="orbitchat-installer-sign-", dir=working) as temporary:
        temporary = Path(temporary)
        source = temporary / "input"
        source.mkdir()
        canonical = source / name
        canonical.write_bytes(original)
        provenance = temporary / "signature.json"
        environment = builder.clean_environment(signing=True)
        if not environment.get("SIGNING_CERTIFICATE_THUMBPRINT"):
            raise ValueError("Installer signing requires the existing CurrentUser/My certificate thumbprint environment")
        shell = shutil.which("pwsh")
        if not shell:
            raise ValueError("Existing PowerShell 7 is required for the canonical signer")
        command = [shell, "-NoLogo", "-NoProfile", "-NonInteractive", "-File", signer,
                   "-InputDirectory", source, "-PublicTrust", policy, "-Output", provenance,
                   "-SigningPurpose", "installer", "-InstallerRole", role, "-InstallerVersion", version]
        builder.execute(command, environment=environment, timeout=180)
        record = json.loads(provenance.read_text(encoding="utf-8-sig"))
        executable = record.get("executables", {}).get(name, {})
        signed = canonical.read_bytes()
        if (set(record.get("executables", {})) != {name} or executable.get("status") != "Valid"
                or executable.get("sha256") != builder.digest(signed) or executable.get("size") != len(signed)):
            raise ValueError("Canonical signer receipt does not bind the signed compiler bytes")
        verified = builder.verify_windows_file(canonical, policy, authority)
        if file.read_bytes() != original:
            raise ValueError("Compiler input changed during isolated signing")
        signed_artifact = receipts / f"{role}-{identifier}.exe"
        with signed_artifact.open("xb") as output:
            output.write(signed)
        # Inno receives precisely the signed bytes; no PE resources are edited.
        file.write_bytes(signed)
        receipt = {"schema": 1, "role": role, "version": version,
                   "compiler_input": relative.as_posix(), "unsigned_sha256": builder.digest(original),
                   "signed_sha256": builder.digest(signed), "signed_artifact": str(signed_artifact),
                   "canonical_signer_receipt": record, "authority": verified}
        with (receipts / f"{role}-{identifier}.json").open("x", encoding="utf-8") as output:
            json.dump(receipt, output, indent=2)
            output.write("\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--context", type=Path, required=True)
    parser.add_argument("--file", type=Path, required=True)
    args = parser.parse_args()
    sign_compiler_file(args.context, args.file)


if __name__ == "__main__":
    main()
