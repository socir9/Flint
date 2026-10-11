"""Behavioral tests for installer payload validation and compiler integration."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zipfile
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("windows_installer", SCRIPTS / "build-windows-installer.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


def trust():
    return {"profile": "private-self-signed", "source": "https://example.org/native/", "keys": {"key": "public"},
            "windowsPublisher": {"name": "OrbitChat Private Release", "thumbprints": ["A" * 40], "requireTimestamp": False}}


def archive(root, *, version="1.2.3", identity_version=None, extra=None, mismatch=False):
    cfg = trust()
    identity_hash = hashlib.sha256(json.dumps(cfg, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    identity = {"name": "OrbitChat", "version": identity_version or version, "runtime": "Rust", "javascript_runtime": False,
                "update_profile": cfg["profile"], "update_trust_identity": identity_hash, "update_trust_public": cfg}
    helper = {**identity, "name": "OrbitChat native updater", "installer_lifecycle": True}
    files = {"orbitchat.exe": b"MZapplication", "Flint.exe": b"MZapplication", "orbitchat-update.exe": b"MZhelper",
             "build-identity.json": json.dumps({"application": identity, "helper": helper}).encode(),
             "LICENSE": b"license", "msvcp140.dll": b"CRT1", "vcruntime140.dll": b"CRT2", "vcruntime140_1.dll": b"CRT3"}
    marker = {"schema": 1, "name": "OrbitChat", "runtime": "Rust", "version": version,
              "files": [{"path": name, "size": len(data), "sha256": hashlib.sha256(data).hexdigest(), "executable": False}
                        for name, data in files.items()]}
    if mismatch:
        marker["files"][0]["sha256"] = "0" * 64
    files["native-install.json"] = json.dumps(marker).encode()
    package = root / "signed.zip"
    with zipfile.ZipFile(package, "w") as output:
        for name, data in files.items():
            output.writestr(name, data)
        if extra:
            output.writestr(extra, b"unowned")
    return package, cfg


class InstallerTests(unittest.TestCase):
    def test_source_drift_never_exports_a_runnable_installer(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary)
            template=root/'template.iss';template.write_bytes(b'new source')
            setup_source=root/'compiled.exe';setup_source.write_bytes(b'MZsigned setup')
            uninstaller_source=root/'uninstall.exe';uninstaller_source.write_bytes(b'MZsigned uninstaller')
            output=root/'output';output.mkdir()
            receipt={'inputs':{'template.iss':hashlib.sha256(b'old source').hexdigest()}}
            with mock.patch.object(module,'REPOSITORY',root):
                with self.assertRaises(ValueError):
                    module.export_installer_files(receipt,setup_source,uninstaller_source,output/'Setup.exe',output/'Uninstall.exe')
            self.assertEqual(list(output.iterdir()),[])

    def test_payload_receipt_and_compilation_share_an_immutable_archive_snapshot(self):
        with tempfile.TemporaryDirectory() as temporary:
            package,cfg=archive(Path(temporary))
            original=package.read_bytes()
            snapshot,checksum=module.snapshot_package(package)
            package.write_bytes(b'concurrent replacement after inspection')
            files,version,_=module.inspect_package(snapshot,cfg)
            self.assertEqual(version,'1.2.3')
            self.assertEqual(files['LICENSE'],b'license')
            self.assertEqual(checksum,hashlib.sha256(original).hexdigest())

    def test_version_and_complete_payload_come_from_matching_native_identity(self):
        with tempfile.TemporaryDirectory() as temporary:
            package, cfg = archive(Path(temporary))
            files, version, identity = module.inspect_package(package, cfg)
            self.assertEqual(version, "1.2.3")
            self.assertEqual(files["LICENSE"], b"license")
            self.assertEqual(identity["application"]["version"], "1.2.3")

    def test_identity_version_trust_and_inventory_mismatches_fail_closed(self):
        for mutation in ["version", "trust", "hash"]:
            with self.subTest(mutation=mutation), tempfile.TemporaryDirectory() as temporary:
                package, cfg = archive(Path(temporary), identity_version="9.9.9" if mutation == "version" else None,
                                       mismatch=mutation == "hash")
                if mutation == "trust":
                    cfg["windowsPublisher"]["name"] = "Different Publisher"
                with self.assertRaises(ValueError):
                    module.inspect_package(package, cfg)

    def test_unknown_traversal_and_case_alias_entries_are_rejected(self):
        for name in ["operator.txt", "../outside", "OrbitChat.exe", "runtime/CON", "uninstall/unins000.exe"]:
            with self.subTest(name=name), tempfile.TemporaryDirectory() as temporary:
                package, cfg = archive(Path(temporary), extra=name)
                with self.assertRaises(ValueError):
                    module.inspect_package(package, cfg)

    def test_marker_duplicate_and_unknown_fields_are_rejected_before_compilation(self):
        for mutation in ["duplicate", "unknown"]:
            with self.subTest(mutation=mutation), tempfile.TemporaryDirectory() as temporary:
                package, cfg = archive(Path(temporary))
                with zipfile.ZipFile(package) as source:
                    files = {name: source.read(name) for name in source.namelist()}
                marker = files["native-install.json"].decode()
                if mutation == "duplicate":
                    marker = marker.replace('"schema": 1', '"schema": 1, "schema": 1')
                else:
                    value = json.loads(marker)
                    value["unowned_field"] = True
                    marker = json.dumps(value)
                files["native-install.json"] = marker.encode()
                with zipfile.ZipFile(package, "w") as output:
                    for name, data in files.items():
                        output.writestr(name, data)
                with self.assertRaises(ValueError):
                    module.inspect_package(package, cfg)

    def test_old_helper_identity_requires_explicit_compiler_smoke(self):
        with tempfile.TemporaryDirectory() as temporary:
            package, cfg = archive(Path(temporary))
            with zipfile.ZipFile(package) as source:
                files = {name: source.read(name) for name in source.namelist()}
            identity = json.loads(files["build-identity.json"])
            del identity["helper"]["installer_lifecycle"]
            files["build-identity.json"] = json.dumps(identity).encode()
            marker = json.loads(files["native-install.json"])
            for entry in marker["files"]:
                if entry["path"] == "build-identity.json":
                    entry["size"] = len(files["build-identity.json"])
                    entry["sha256"] = hashlib.sha256(files["build-identity.json"]).hexdigest()
            files["native-install.json"] = json.dumps(marker).encode()
            with zipfile.ZipFile(package, "w") as output:
                for name, data in files.items():
                    output.writestr(name, data)
            with self.assertRaises(ValueError):
                module.inspect_package(package, cfg)
            _, version, _ = module.inspect_package(package, cfg, require_installer_lifecycle=False)
            self.assertEqual(version, "1.2.3")

    def test_source_drift_after_compile_is_rejected_instead_of_receipted(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            file = root / "template.iss"
            file.write_bytes(b"checked source")
            receipt = {"inputs": {"template.iss": hashlib.sha256(b"checked source").hexdigest()}}
            with mock.patch.object(module, "REPOSITORY", root):
                module.verify_source_inputs(receipt)
                file.write_bytes(b"changed while compiling")
                with self.assertRaises(ValueError):
                    module.verify_source_inputs(receipt)

    def test_payload_receipt_binds_exact_source_receipt_bytes_not_another_json_encoding(self):
        with tempfile.TemporaryDirectory() as temporary:
            receipt = Path(temporary) / "source.json"
            checksum = module.save_source_receipt(receipt, {"schema": 1, "inputs": {"template.iss": "a" * 64}})
            self.assertEqual(checksum, hashlib.sha256(receipt.read_bytes()).hexdigest())

    def test_output_is_new_and_confined_to_native_artifacts(self):
        with tempfile.TemporaryDirectory() as temporary:
            native = Path(temporary) / "native"
            native.mkdir()
            output = native / "artifacts/new-installer"
            self.assertEqual(module.reserve_output(output, native), output)
            (output / "historical").write_bytes(b"preserve")
            with self.assertRaises(ValueError):
                module.reserve_output(output, native)
            self.assertEqual((output / "historical").read_bytes(), b"preserve")
            with self.assertRaises(ValueError):
                module.reserve_output(Path(temporary) / "outside", native)

    def test_existing_png_becomes_a_standard_single_image_ico_without_pixel_changes(self):
        png = (SCRIPTS.parent / "assets/flint-installer.png").read_bytes()
        ico = module.png_icon(png)
        self.assertEqual(struct.unpack("<HHH", ico[:6]), (0, 1, 1))
        size, offset = struct.unpack("<II", ico[14:22])
        self.assertEqual(ico[offset:offset + size], png)

    @unittest.skipUnless(os.name == "nt", "Existing Windows Inno compiler required")
    def test_real_template_compiles_without_creating_or_running_an_installer(self):
        compiler = Path("C:/Program Files (x86)/Inno Setup 6/ISCC.exe")
        self.assertTrue(compiler.is_file(), "Pinned existing compiler must be available")
        self.assertEqual(module.compiler_receipt(compiler)["reviewed_distribution_version"], "6.2.2")
        with tempfile.TemporaryDirectory() as temporary:
            stage = Path(temporary)
            package, cfg = archive(stage)
            files, version, _ = module.inspect_package(package, cfg)
            include = module.generate_inputs(stage, files, version, cfg)
            # Output-disabled compilation parses the actual production template.
            # This callback deliberately fails if the compiler tries to sign.
            fail_callback = subprocess.list2cmdline([sys.executable, "-c", "raise RuntimeError('No signing in syntax smoke')"]).replace('"', '$q') + " $f"
            output = subprocess.run([str(compiler), "/O-", "/J" + str(include), "/Sorbitchat=" + fail_callback,
                                     str(SCRIPTS.parent / "packaging/windows-installer.iss")], capture_output=True, text=True)
            self.assertEqual(output.returncode, 0, output.stdout + output.stderr)
            self.assertFalse(list((stage / "compiled").glob("*.exe")))


class CallbackTests(unittest.TestCase):
    def test_exact_compiler_uninstaller_temp_is_signed_as_one_canonical_owned_executable(self):
        callback = module.load_module("installer_callback_test", SCRIPTS / "installer-sign-callback.py")
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "signed-cache").mkdir()
            (root / "receipts").mkdir()
            source = root / "signed-cache/uninst.e32.tmp"
            source.write_bytes(b"MZowned compiler bytes")
            policy = root / "public.json"
            policy.write_text(json.dumps(trust()))
            authority = root / "authority.exe"
            authority.write_bytes(b"MZauthority fixture")
            context = root / "context.json"
            context.write_text(json.dumps({"schema": 1, "version": "1.2.3", "working_directory": str(root),
                                           "public_trust": str(policy), "receipts": str(root / "receipts"),
                                           "signer": str(SCRIPTS / "windows-authenticode-sign.ps1"), "authority_tool": str(authority)}))

            def signer_double(command, *, environment, timeout):
                self.assertNotIn("SIGNING_CERTIFICATE_PFX_BASE64", environment)
                self.assertNotIn("SIGNING_CERTIFICATE_PASSWORD", environment)
                self.assertEqual(command[command.index("-InstallerRole") + 1], "uninstaller")
                inputs = list(Path(command[command.index("-InputDirectory") + 1]).iterdir())
                self.assertEqual([file.name for file in inputs], ["OrbitChat-Uninstall-1.2.3-x86_64.exe"])
                inputs[0].write_bytes(b"MZowned compiler bytesSIGNED")
                receipt = {"executables": {inputs[0].name: {"status": "Valid", "size": 28,
                            "sha256": hashlib.sha256(b"MZowned compiler bytesSIGNED").hexdigest()}}}
                Path(command[command.index("-Output") + 1]).write_text(json.dumps(receipt))
                return ""

            with mock.patch.dict(os.environ, {"SIGNING_CERTIFICATE_THUMBPRINT": "A" * 40,
                                             "SIGNING_CERTIFICATE_PFX_BASE64": "test-only-secret",
                                             "SIGNING_CERTIFICATE_PASSWORD": "test-only-secret"}), \
                    mock.patch.object(callback.builder, "execute", side_effect=signer_double), \
                    mock.patch.object(callback.builder, "verify_windows_file", return_value={"status": "OS-valid"}), \
                    mock.patch.object(callback.shutil, "which", return_value="pwsh"):
                callback.sign_compiler_file(context, source)
            self.assertEqual(source.read_bytes(), b"MZowned compiler bytesSIGNED")
            records = list((root / "receipts").glob("*.json"))
            self.assertEqual(len(records), 1)
            receipt = json.loads(records[0].read_text())
            self.assertEqual(receipt["role"], "uninstaller")
            self.assertEqual(Path(receipt["signed_artifact"]).read_bytes(), b"MZowned compiler bytesSIGNED")


if __name__ == "__main__":
    unittest.main()
