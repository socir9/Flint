"""The E2E harness must distinguish rejected handoff from a started update."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('actual_update', Path(__file__).with_name('actual-update-e2e.py'))
driver = importlib.util.module_from_spec(spec)
spec.loader.exec_module(driver)


class RejectedHandoff(unittest.TestCase):
    def test_prepared_rejection_preserves_both_installed_images(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            install = root / 'app'
            install.mkdir()
            for name in ['orbitchat.exe', 'orbitchat-update.exe']:
                (install / name).write_bytes(name.encode())
            hashes = {name: driver.sha(install / name) for name in ['orbitchat.exe', 'orbitchat-update.exe']}
            journal = root / 'journal.json'
            journal.write_text(json.dumps({'phase': 'prepared'}))
            driver.verify_rejected_handoff(journal, install, hashes)
            (root / 'helper-ready.json').write_text('{}')
            with self.assertRaises(RuntimeError):
                driver.verify_rejected_handoff(journal, install, hashes)
            (root / 'helper-ready.json').unlink()
            journal.write_text(json.dumps({'phase': 'starting'}))
            with self.assertRaises(RuntimeError):
                driver.verify_rejected_handoff(journal, install, hashes)
            journal.write_text(json.dumps({'phase': 'prepared'}))
            (install / 'orbitchat-update.exe').write_bytes(b'changed')
            with self.assertRaises(RuntimeError):
                driver.verify_rejected_handoff(journal, install, hashes)


if __name__ == '__main__':
    unittest.main()
