"""Local SDK entry points must reuse the CI profile and honor explicit overrides."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name('native-cargo.ps1')
SETTINGS = ['CARGO_BUILD_JOBS', 'CARGO_INCREMENTAL', 'CARGO_PROFILE_DEV_DEBUG', 'CARGO_PROFILE_TEST_DEBUG']


@unittest.skipUnless(os.name == 'nt', 'Windows SDK wrapper only')
class NativeCargoProfileTests(unittest.TestCase):
    def invoke(self, overrides):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'sdk/lib').mkdir(parents=True)
            (root / 'sdk/lib/gstreamer-1.0.lib').touch()
            probe = root / 'probe.py'
            probe.write_text('import json,os\nprint(json.dumps({name:os.environ.get(name) for name in '+repr(SETTINGS)+'}))\n')
            quote = lambda value: "'" + str(value).replace("'", "''") + "'"
            entry = root / 'run.ps1'
            entry.write_text('& '+quote(SCRIPT)+' -CommandArguments @('+quote(sys.executable)+','+quote(probe)+')\nexit $LASTEXITCODE\n')
            env = {name:value for name,value in os.environ.items() if name not in SETTINGS}
            env.update(ORBITCHAT_GSTREAMER_SDK=str(root / 'sdk'), **overrides)
            result = subprocess.run(['pwsh','-NoProfile','-File',str(entry)],env=env,capture_output=True,text=True,timeout=30)
            self.assertEqual(result.returncode,0,result.stderr)
            return json.loads(result.stdout)

    def test_missing_settings_use_bounded_shared_verification_profile(self):
        self.assertEqual(self.invoke({}), dict(zip(SETTINGS, ['2','0','0','0'])))

    def test_explicit_developer_profile_is_preserved(self):
        values = dict(zip(SETTINGS, ['1','1','2','2']))
        self.assertEqual(self.invoke(values), values)


if __name__ == '__main__':
    unittest.main()
