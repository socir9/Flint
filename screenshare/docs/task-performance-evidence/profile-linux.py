from pathlib import Path
import json,subprocess
task=Path('/home/scr/flint-task-performance-20261012')
cache=Path('/home/scr/flint-build-0.2.5-273f5c9-20261011')
script='''set -eu
python /record.py linux-release-profile cargo build --offline --locked --release --workspace --manifest-path screenshare/Cargo.toml --bin screenshare --bin orbitchat-update --bin orbitchat-release --timings
'''
cmd=['docker','run','--rm','--name','flint-task-performance','--label','orbitchat.task=task-performance-20261012','--network','none','--cpus','4','--memory','6g','-e','DISABLE_TELEMETRY=1','-e','CARGO_HOME=/cargo','-e','CARGO_TARGET_DIR=/build','-e','CARGO_BUILD_JOBS=4','-e','CARGO_INCREMENTAL=0','-e','ORBI_BUILD_ROOT=/source','-e','ORBI_EVIDENCE_DIR=/source/evidence','-v',str(task/'source')+':/source','-v',str(task/'record.py')+':/record.py:ro','-v',str(cache/'target')+':/build','-v',str(cache/'cargo')+':/cargo','flint-release:0.2.5','sh','-c',script]
with (task/'profile-launch.log').open('wb') as log:
 p=subprocess.Popen(cmd,stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT,start_new_session=True,close_fds=True)
print(json.dumps({'pid':p.pid}))
