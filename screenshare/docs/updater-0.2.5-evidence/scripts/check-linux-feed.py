import json
from pathlib import Path
import subprocess

helper = '/usr/bin/orbitchat-update'
store = '/tmp/flint-feed-025-owned'
def run(action, current):
    completed = subprocess.run([helper, action, store, current], check=True, capture_output=True, text=True)
    value = json.loads(completed.stdout)
    assert value['version'] == '0.2.5', value
    return value
identity = json.loads(subprocess.check_output([helper, '--build-info'], text=True))
assert identity['version'] == '0.2.4'
check = run('check', '0.2.4')
assert check['status'] == 'available', check
download = run('download', '0.2.4')
assert download['status'] == 'downloaded' and download['rollback'] and not download['rollback_error'], download
print(json.dumps({'result':'PASS', 'helper_version':identity['version'], 'check':check,
                  'verified_download':download, 'rollback_download':'PASS', 'graphical_transaction':'NOT RUN'}))
