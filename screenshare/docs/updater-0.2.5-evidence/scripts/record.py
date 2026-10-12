import datetime
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

name, *command = sys.argv[1:]
root = Path(__file__).resolve().parents[2]
output = root / 'screenshare/docs/updater-0.2.5-evidence'
output.mkdir(parents=True, exist_ok=True)
env = os.environ.copy()
env.update(DISABLE_TELEMETRY='1', CARGO_BUILD_JOBS='4', CARGO_INCREMENTAL='0',
           CARGO_PROFILE_DEV_DEBUG='0', CARGO_PROFILE_TEST_DEBUG='0')
start = time.time()
with (output / (name + '.log')).open('wb') as log:
    child = subprocess.run(command, cwd=root, env=env, stdout=log, stderr=subprocess.STDOUT)
value = {'name': name, 'command': command, 'platform': platform.system(),
         'source': 'local-process', 'exit_code': child.returncode,
         'result': 'PASS' if child.returncode == 0 else 'FAIL',
         'started_at': datetime.datetime.fromtimestamp(start, datetime.timezone.utc).isoformat(),
         'duration_seconds': round(time.time()-start, 3), 'log': name + '.log'}
(output / (name + '.json')).write_text(json.dumps(value, indent=2), encoding='utf-8')
print(json.dumps(value))
sys.exit(child.returncode)
