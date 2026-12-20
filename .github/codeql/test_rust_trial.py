"""Recovery tests with synthetic reports. No network or runner credentials."""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import rust_trial as trial


@unittest.skipUnless(os.name == "posix", "Runner recovery uses POSIX file permissions")
class BackupTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.report = self.root / "trial.sarif"
        self.report.write_bytes(b'{"runs":[]}')
        self.sha = "a" * 40
        self.backup = self.root / "flint-rust-sarif"

    def save(self, attempt="1", checksum=None):
        with patch.dict(os.environ, {
            "RUNNER_TOOL_CACHE": str(self.root), "GITHUB_RUN_ID": "42",
            "GITHUB_RUN_ATTEMPT": attempt, "GITHUB_SHA": self.sha,
        }):
            return trial.save_report(self.report, checksum or trial.digest(self.report))

    def test_exact_bytes_and_no_overwrite(self):
        saved = self.save()
        self.assertEqual(saved, self.backup / f"42-1-{self.sha}.sarif")
        self.assertEqual(saved.read_bytes(), self.report.read_bytes())
        self.assertEqual(saved.stat().st_mode & 0o777, 0o600)
        self.assertEqual(saved.parent.stat().st_mode & 0o777, 0o700)
        with self.assertRaises(FileExistsError):
            self.save()
        self.assertNotEqual(saved, self.save("2"))
        self.assertEqual(len(list(self.backup.iterdir())), 2)

    def test_digest_mismatch_and_invalid_attempt(self):
        with self.assertRaises(ValueError):
            self.save(checksum="0" * 64)
        with self.assertRaises(ValueError):
            self.save(attempt="../bad")
        self.assertFalse(list(self.backup.glob("*")))

    def test_reject_unsafe_directory(self):
        self.backup.mkdir()
        self.backup.chmod(0o755)
        with self.assertRaises(ValueError):
            self.save()

    def test_reject_symlink(self):
        self.backup.symlink_to(self.root, target_is_directory=True)
        with self.assertRaises(ValueError):
            self.save()


if __name__ == "__main__":
    unittest.main()
