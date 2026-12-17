import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).parent


def job(bw_bytes, iops, p99_ns, error=0, write=False):
    side = {"bw_bytes": bw_bytes, "iops": iops, "clat_ns": {"percentile": {"99.000000": p99_ns}}}
    empty = {"bw_bytes": 0, "iops": 0, "clat_ns": {"percentile": {"99.000000": 0}}}
    return {"error": error, "read": empty if write else side, "write": side if write else empty}


class FioParseTest(unittest.TestCase):
    def run_parse(self, jobs):
        with tempfile.TemporaryDirectory() as tmp:
            for index, item in enumerate(jobs, 1):
                (Path(tmp) / f"f{index}.json").write_text(json.dumps({"jobs": [item]}))
            return subprocess.run(
                [sys.executable, str(HERE / "fio_parse.py"), tmp],
                capture_output=True, text=True,
            )

    def test_values(self):
        result = self.run_parse([
            job(1048576 * 100, 100, 1000),
            job(1048576 * 50, 50, 2000, write=True),
            job(0, 1234, 3000),
            job(0, 4321, 4000, write=True),
        ])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "100.00,50.00,1234,4321,3,4")

    def test_fio_error_fails(self):
        result = self.run_parse([job(1, 1, 1, error=5), job(1, 1, 1), job(1, 1, 1), job(1, 1, 1)])
        self.assertNotEqual(result.returncode, 0)

    def test_missing_file_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            result = subprocess.run(
                [sys.executable, str(HERE / "fio_parse.py"), tmp],
                capture_output=True, text=True,
            )
            self.assertNotEqual(result.returncode, 0)


if __name__ == "__main__":
    unittest.main()
