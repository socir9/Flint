from pathlib import Path
import json
import subprocess

root = Path.cwd()
helper = root/'screenshare/artifacts/release-0.2.5/windows-runtime-final/orbitchat-update.exe'
store = root/'.codex/updater-server-task/windows-feed-check'
def run(action, current):
    completed = subprocess.run([str(helper), action, str(store), current], check=True, capture_output=True, text=True)
    value = json.loads(completed.stdout)
    assert value['version'] == '0.2.5', value
    return value
check = run('check', '0.2.4')
assert check['status'] == 'available', check
download = run('download', '0.2.4')
assert download['status'] == 'downloaded', download
current = run('check', '0.2.5')
assert current['status'] == 'up-to-date', current
print(json.dumps({'result':'PASS', 'older_client':check, 'verified_download':download, 'current_client':current, 'installation':'NOT RUN'}))
