"""Protect the existing web parent for the CAS operation, restoring its owner."""
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

task = Path('/home/scr/flint-build-0.2.5-273f5c9-20261011')
bundle = Path('/home/scr/flint-bundle-0.2.5-273f5c9-20261011')
action = sys.argv[1]
assert action in {'dry-run', 'activate', 'extras'}
descriptor = os.open('/var/www/html', os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
before = os.fstat(descriptor)
assert (before.st_uid, before.st_gid, stat.S_IMODE(before.st_mode)) == (1000, 1001, 0o755)
try:
    os.fchown(descriptor, 0, before.st_gid)
    assert os.stat('/var/www/html').st_ino == before.st_ino
    if action == 'extras':
        command = ['python3', str(bundle/'activate-extras.py')]
    else:
        command = ['python3', '/opt/orbitchat-native-tools/0.1.14-94ca001/activate-native-feed.py',
                   '--bundle', str(bundle), '--feed-dir', '/var/www/html/orbitchat-native',
                   '--public-trust', '/opt/orbitchat-native-tools/0.1.14-94ca001/public-trust.json',
                   '--verifier', '/opt/orbitchat-native-tools/0.1.14-94ca001/orbitchat-release',
                   '--expected-current-sha256', '978f62e7a7837b5db77a507345c21e9ff7bf5b93a1adb4ec04563cd68026b379']
        if action == 'activate':
            assert json.loads((task/'source/screenshare/docs/updater-0.2.5-evidence/native-dry-run-final.json').read_bytes())['exit_code'] == 0
            command += ['--activate']
    completed = subprocess.run(command)
finally:
    os.fchown(descriptor, before.st_uid, before.st_gid)
    os.close(descriptor)
after = os.stat('/var/www/html')
assert (after.st_uid, after.st_gid, stat.S_IMODE(after.st_mode), after.st_ino) == (before.st_uid, before.st_gid, stat.S_IMODE(before.st_mode), before.st_ino)
print(json.dumps({'web_parent_restored':True, 'uid':after.st_uid, 'gid':after.st_gid, 'mode':'0755'}))
sys.exit(completed.returncode)
