"""Publication must select verified producer bytes, never a stale version glob."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from package_receipt import current_package


class PackageReceiptTests(unittest.TestCase):
    def fixture(self, root, name="OrbitChat-Rust-0.1.12-native-runtime-windows-x86_64.zip"):
        package = root / name
        package.write_bytes(b"current producer bytes")
        digest = hashlib.sha256(package.read_bytes()).hexdigest()
        (root / "SHA256SUMS.txt").write_text(f"{digest}  {name}\n", encoding="utf-8")
        return package

    def test_current_receipt_selects_new_version_while_preserving_historical_package(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            old = root / "OrbitChat-Rust-0.1.1-native-runtime-windows-x86_64.zip"
            old.write_bytes(b"historical")
            selected = self.fixture(root)
            self.assertEqual(current_package(root, "windows"), selected)
            self.assertEqual(old.read_bytes(), b"historical")

    def test_tampered_current_package_is_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            selected = self.fixture(root)
            selected.write_bytes(b"tampered")
            with self.assertRaisesRegex(ValueError, "digest"):
                current_package(root, "windows")

    def test_traversal_ambiguous_receipt_and_wrong_platform_are_rejected(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            selected = self.fixture(root)
            line = (root / "SHA256SUMS.txt").read_text()
            for text in [line + line, line.replace(selected.name, "../" + selected.name),
                         line.replace(selected.name, "wrong.exe")]:
                (root / "SHA256SUMS.txt").write_text(text)
                with self.assertRaises(ValueError):
                    current_package(root, "windows")

    def test_arch_receipt_accepts_current_pkgrel_without_a_hardcoded_two(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            selected = self.fixture(root, "orbitchat-rust-0.1.12-4-x86_64.pkg.tar.zst")
            self.assertEqual(current_package(root, "arch"), selected)


if __name__ == "__main__":
    unittest.main()
