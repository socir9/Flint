import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

SCRIPT = Path(__file__).with_name("package-runtime.py")

class WindowsPackageTests(unittest.TestCase):
    def test_dependency_notices_keep_contents_and_inventory_on_both_platforms(self):
        spec = importlib.util.spec_from_file_location("package_runtime", SCRIPT)
        module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "crate"
            source.mkdir()
            text = b"upstream notice\r\n"
            (source / "LICENSE").write_bytes(text)
            metadata = {"packages": [{"name": "sample", "version": "1.0", "license": "MIT",
                                      "manifest_path": str(source / "Cargo.toml"), "license_file": "LICENSE"}]}
            with patch.object(module.subprocess, "check_output", return_value=json.dumps(metadata)):
                for windows in (True, False):
                    stage = root / ("windows" if windows else "arch")
                    stage.mkdir()
                    module.notices(stage, "Cargo.toml", windows=windows)
                    folder = stage / "licenses"
                    entry = "sample-1.0/LICENSE"
                    self.assertEqual(json.loads((folder / "inventory.json").read_text())[0]["files"], ["LICENSE"])
                    self.assertTrue((folder / "ui/Inter-OFL.txt").is_file())
                    if windows:
                        self.assertFalse((folder / entry).exists())
                        with zipfile.ZipFile(folder / "dependencies.zip") as notices:
                            self.assertEqual(notices.namelist(), [entry])
                            self.assertEqual(notices.read(entry), text)
                    else:
                        self.assertEqual((folder / entry).read_bytes(), text)

    def fixture(self, root):
        stage = root / "runtime"
        stage.mkdir()
        (stage / "orbitchat.exe").write_bytes(b"new signed app")
        (stage / "ScreenShare.exe").write_bytes(b"new signed app")
        (stage / "Flint.exe").write_bytes(b"new signed app")
        (stage / "orbitchat-update.exe").write_bytes(b"signed independent helper")
        identity = {"version":"0.2.0", "runtime":"Rust", "javascript_runtime":False, "update_profile":"fixture", "update_trust_identity":"a"*64}
        (stage / "build-identity.json").write_text(json.dumps({"application":dict(identity, name="OrbitChat", product="ScreenShare"), "helper":dict(identity, name="OrbitChat native updater")}))
        return stage

    def invoke(self, stage, output):
        return subprocess.run([sys.executable, str(SCRIPT), "zip-windows", "--input", str(stage), "--output", str(output)], capture_output=True, text=True)

    def test_inventory_covers_post_signing_bytes_and_legacy_entrypoint(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp); stage = self.fixture(root); output = root / "ScreenShare-0.2.0.zip"
            result = self.invoke(stage, output)
            self.assertEqual(result.returncode, 0, result.stderr)
            with zipfile.ZipFile(output) as archive:
                marker = json.loads(archive.read("native-install.json"))
                self.assertEqual(archive.read("Flint.exe"), archive.read("orbitchat.exe"))
                self.assertEqual(marker["name"], "OrbitChat")
                self.assertEqual(marker["version"], "0.2.0")
                inventory = {entry["path"]: entry for entry in marker["files"]}
                self.assertEqual(set(inventory), set(archive.namelist()) - {"native-install.json"})
                for path, entry in inventory.items():
                    data = archive.read(path)
                    self.assertEqual(entry["sha256"], hashlib.sha256(data).hexdigest())
                    self.assertEqual(entry["size"], len(data))

    def test_rejects_mismatched_compatibility_alias(self):
        for name in ("ScreenShare.exe", "Flint.exe"):
            with self.subTest(alias=name), tempfile.TemporaryDirectory() as temp:
                root = Path(temp); stage = self.fixture(root); (stage / name).write_bytes(b"different client")
                self.assertNotEqual(self.invoke(stage, root / "bad.zip").returncode, 0)
                self.assertFalse((root / "bad.zip").exists())

    def test_rejects_helper_identity_mismatch(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp); stage = self.fixture(root)
            identity = json.loads((stage / "build-identity.json").read_text()); identity["helper"]["version"] = "0.1.14"
            (stage / "build-identity.json").write_text(json.dumps(identity))
            self.assertNotEqual(self.invoke(stage, root / "bad.zip").returncode, 0)

    def test_preserves_existing_artifact(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp); stage = self.fixture(root); output = root / "previous.zip"; output.write_bytes(b"historical")
            self.assertNotEqual(self.invoke(stage, output).returncode, 0)
            self.assertEqual(output.read_bytes(), b"historical")

    def test_refuses_to_archive_output_inside_runtime(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp); stage = self.fixture(root)
            self.assertNotEqual(self.invoke(stage, stage / "recursive.zip").returncode, 0)
            self.assertFalse((stage / "recursive.zip").exists())

    def test_bundles_only_named_media_executables_with_upstream_notices(self):
        spec = importlib.util.spec_from_file_location("package_runtime", SCRIPT)
        module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp); runtime = root / "package/tools/ffmpeg/bin"; runtime.mkdir(parents=True)
            destination = root / "stage"; destination.mkdir()
            for name in ("ffmpeg.exe", "ffplay.exe", "ffprobe.exe", "unrelated.exe", "codec.dll"):
                (runtime / name).write_bytes(name.encode())
            (runtime.parent / "LICENSE").write_text("fixture upstream license")
            (runtime.parent / "README.txt").write_text("fixture readme")
            legal = root / "package/legal"; legal.mkdir(); (legal / "LICENSE.txt").write_text("fixture legal license"); (legal / "VERIFICATION.txt").write_text("fixture verification")
            module.bundle_runtime(runtime, destination)
            self.assertEqual((destination / "ffmpeg.exe").read_bytes(), b"ffmpeg.exe")
            self.assertTrue((destination / "ffplay.exe").exists())
            self.assertTrue((destination / "ffprobe.exe").exists())
            self.assertTrue((destination / "codec.dll").exists())
            self.assertFalse((destination / "unrelated.exe").exists())
            self.assertEqual((destination / "licenses/ffmpeg/upstream-LICENSE").read_text(), "fixture upstream license")
            self.assertTrue((destination / "licenses/ffmpeg/VERIFICATION.txt").exists())

if __name__ == "__main__":
    unittest.main()
