"""Compile real SDK resources and inspect linked PE metadata without running the PE."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

NATIVE = Path(__file__).resolve().parents[1]


class WindowsVersionResourceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(prefix="orbitchat-version-resource-")
        cls.scratch = Path(cls.temporary.name)
        cls.builder = cls.scratch / ("resource-builder.exe" if sys.platform == "win32" else "resource-builder")
        utility = (NATIVE / "build/windows-version-resource.rs").as_posix()
        source = cls.scratch / "resource-builder.rs"
        source.write_text(f'#[path = r#"{utility}"#] mod resource;\n'
                          'fn main() { let args: Vec<_> = std::env::args().collect(); '
                          'resource::compile(&args[1], &args[2]).unwrap(); }\n', encoding="utf-8")
        subprocess.run(["rustc", "--edition=2024", str(source), "-o", str(cls.builder)], check=True)

    @classmethod
    def tearDownClass(cls):
        cls.temporary.cleanup()

    def test_linux_target_does_not_require_windows_sdk_or_version_inputs(self):
        environment = {**os.environ, "CARGO_CFG_TARGET_OS": "linux",
                       "ORBITCHAT_WINDOWS_RC": str(self.scratch / "missing-rc.exe")}
        for name in ["CARGO_PKG_VERSION", "OUT_DIR"]:
            environment.pop(name, None)
        output = subprocess.check_output([str(self.builder), "orbitchat", "OrbitChat"],
                                         env=environment, text=True)
        self.assertNotIn("rustc-link-arg", output)

    @unittest.skipUnless(sys.platform == "win32", "Real SDK/PE verification requires Windows")
    def test_client_and_helper_pe_versions_match_cargo_version(self):
        executable_source = self.scratch / "pe-fixture.rs"
        executable_source.write_text("fn main() {}\n", encoding="utf-8")
        environment = {**os.environ, "DISABLE_TELEMETRY": "1", "CARGO_CFG_TARGET_OS": "windows",
                       "CARGO_CFG_TARGET_ENV": "msvc", "CARGO_PKG_VERSION": "0.1.1",
                       "OUT_DIR": str(self.scratch)}
        for name, description in [("orbitchat", "OrbitChat desktop client"),
                                  ("orbitchat-update", "OrbitChat native updater")]:
            with self.subTest(binary=name):
                command = [str(self.builder), name, description]
                output = subprocess.check_output(command, env=environment, text=True)
                resource = self.scratch / f"{name}-version.res"
                self.assertIn(f"cargo:rustc-link-arg-bin={name}={resource}", output)
                digest = hashlib.sha256(resource.read_bytes()).hexdigest()
                subprocess.check_output(command, env=environment, text=True)
                self.assertEqual(hashlib.sha256(resource.read_bytes()).hexdigest(), digest)
                executable = self.scratch / f"{name}.exe"
                subprocess.run(["rustc", "--edition=2024", str(executable_source),
                                "-C", f"link-arg={resource}", "-o", str(executable)], check=True)
                script = "$v=(Get-Item -LiteralPath $env:ORBITCHAT_TEST_PE).VersionInfo; " \
                         "$v | Select-Object FileVersion,ProductVersion,FileMajorPart,FileMinorPart," \
                         "FileBuildPart,FilePrivatePart,OriginalFilename,FileDescription,ProductName | ConvertTo-Json -Compress"
                info = json.loads(subprocess.check_output(
                    ["pwsh", "-NoProfile", "-NonInteractive", "-Command", script],
                    env={**environment, "ORBITCHAT_TEST_PE": str(executable)}, text=True))
                self.assertEqual(info["FileVersion"], "0.1.1")
                self.assertEqual(info["ProductVersion"], "0.1.1")
                self.assertEqual([info[field] for field in ["FileMajorPart", "FileMinorPart", "FileBuildPart", "FilePrivatePart"]],
                                 [0, 1, 1, 0])
                self.assertEqual(info["OriginalFilename"], f"{name}.exe")
                self.assertEqual(info["FileDescription"], description)
                self.assertEqual(info["ProductName"], "OrbitChat")
                print(json.dumps({"binary": name, "pe_version_info": info, "resource_sha256": digest}))


if __name__ == "__main__":
    unittest.main()
