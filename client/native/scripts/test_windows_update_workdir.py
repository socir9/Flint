"""Headless reproduction of Windows runtime-CWD rename failures using only temp data."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


CHILD = r"""
import json
import os
from pathlib import Path
import sys

runtime, parked, sibling = map(Path, sys.argv[1:4])
if sys.argv[4] == "safe":
    os.chdir(sibling)
try:
    runtime.rename(parked)
except OSError as error:
    print(json.dumps({"renamed": False, "winerror": error.winerror}))
else:
    print(json.dumps({"renamed": True}))
"""


@unittest.skipUnless(os.name == "nt", "Windows directory-sharing behavior only")
class WindowsUpdateWorkingDirectory(unittest.TestCase):
    def probe(self, safe):
        with tempfile.TemporaryDirectory(prefix="orbitchat-cwd-fixture-") as temporary:
            root = Path(temporary).resolve()
            runtime = root / "runtime"
            sibling = root / "transaction"
            parked = root / "previous-runtime"
            for path in (runtime, sibling, parked):
                self.assertEqual(path.resolve().parent, root)
            runtime.mkdir()
            sibling.mkdir()
            (runtime / "fixture.txt").write_bytes(b"owned synthetic runtime")
            result = subprocess.run(
                [
                    sys.executable,
                    "-c",
                    CHILD,
                    str(runtime),
                    str(parked),
                    str(sibling),
                    "safe" if safe else "inherited",
                ],
                cwd=runtime,
                capture_output=True,
                text=True,
                timeout=10,
                check=True,
                creationflags=subprocess.CREATE_NO_WINDOW,
                env={**os.environ, "DISABLE_TELEMETRY": "1"},
            )
            observation = json.loads(result.stdout)
            self.assertEqual(observation["renamed"], safe)
            if safe:
                self.assertFalse(runtime.exists())
                self.assertEqual(
                    (parked / "fixture.txt").read_bytes(), b"owned synthetic runtime"
                )
            else:
                self.assertIn(observation["winerror"], (5, 32))
                self.assertFalse(parked.exists())
                self.assertEqual(
                    (runtime / "fixture.txt").read_bytes(), b"owned synthetic runtime"
                )
            self.assertTrue(sibling.is_dir())

    def test_inherited_runtime_working_directory_blocks_replacement(self):
        self.probe(safe=False)

    def test_sibling_working_directory_allows_replacement(self):
        self.probe(safe=True)


if __name__ == "__main__":
    unittest.main(verbosity=2)
