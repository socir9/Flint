"""Exercise the staged Arch metadata without invoking a host package manager."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

NATIVE = Path(__file__).resolve().parents[1]


class PackageVersionTests(unittest.TestCase):
    def test_arch_uses_actual_binary_version_without_changing_comment_or_pkgrel(self):
        template = "# historical example: pkgver=0.1.0\npkgver=0.1.1\npkgrel=1\nsha256sums=()\n"
        original_read_text = Path.read_text
        staged = []

        def read_text(path, *args, **kwargs):
            if path == NATIVE / "packaging/PKGBUILD":
                return template
            return original_read_text(path, *args, **kwargs)

        def check_output(command, **kwargs):
            if command[0] == "cargo":
                return json.dumps({"packages": []})
            identity = {"name": "OrbitChat native updater" if "update" in Path(command[0]).name else "OrbitChat",
                        "runtime": "Rust", "javascript_runtime": False, "version": "0.1.2",
                        "update_profile": "fixture", "update_trust_identity": "fixture"}
            return json.dumps(identity)

        def run(command, **kwargs):
            if command[0] == "runuser":
                stage = Path(kwargs["cwd"])
                staged.append((stage / "PKGBUILD").read_text())
                (stage / "orbitchat-rust-0.1.2-1-x86_64.pkg.tar.zst").write_bytes(b"fixture package")
            return subprocess.CompletedProcess(command, 0)

        (NATIVE / "artifacts").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="package-version-", dir=NATIVE / "artifacts") as directory:
            scratch = Path(directory)
            target = scratch / "target"
            (target / "release").mkdir(parents=True)
            for name in ["orbitchat", "orbitchat-update"]:
                (target / "release" / name).write_bytes(b"fixture binary")
            notices = target / "out/livekit_webrtc/notices"
            notices.mkdir(parents=True)
            (notices / "LICENSE.md").write_text("Fixture notices")
            initial_cwd = Path.cwd()
            try:
                with patch.dict(os.environ, {"CARGO_TARGET_DIR": str(target), "DISABLE_TELEMETRY": "1"}), \
                        patch.object(sys, "argv", ["package.py", "arch", "--output", str(scratch / "output")]), \
                        patch.object(Path, "read_text", read_text), \
                        patch.object(subprocess, "check_output", check_output), \
                        patch.object(subprocess, "run", run):
                    runpy.run_path(str(NATIVE / "scripts/package.py"), run_name="__main__")
            finally:
                os.chdir(initial_cwd)
        self.assertEqual(len(staged), 1)
        self.assertIn("\npkgver=0.1.2\n", staged[0])
        self.assertIn("# historical example: pkgver=0.1.0\n", staged[0])
        self.assertIn("\npkgrel=1\n", staged[0])
        self.assertNotIn("sha256sums=()", staged[0])


if __name__ == "__main__":
    unittest.main()
