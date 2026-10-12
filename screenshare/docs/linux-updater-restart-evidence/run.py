from pathlib import Path
import subprocess,json
root=Path('/home/scr/flint-updater-restart-20261012')
cache=Path('/home/scr/flint-build-0.2.5-273f5c9-20261011')
script='''set -eu
python /record.py linux-regression cargo test --offline --locked --release --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib linux_launcher_alias_identity_regression -- --nocapture
python /record.py linux-helper-build cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml -p orbitchat-update --bin orbitchat-update
'''
cmd=['docker','run','--rm','--name','flint-updater-restart-check','--label','orbitchat.task=updater-restart-20261012','--network','none','--cpus','4','--memory','6g','-e','DISABLE_TELEMETRY=1','-e','CARGO_HOME=/cargo','-e','CARGO_TARGET_DIR=/build','-e','CARGO_BUILD_JOBS=4','-e','CARGO_INCREMENTAL=0','-e','ORBI_BUILD_ROOT=/source','-e','ORBI_EVIDENCE_DIR=/source/evidence','-v',str(root/'source')+':/source','-v',str(root/'record.py')+':/record.py:ro','-v',str(cache/'target')+':/build','-v',str(cache/'cargo')+':/cargo','flint-release:0.2.5','sh','-c',script]
with (root/'launch.log').open('wb') as log:
    p=subprocess.Popen(cmd,stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT,start_new_session=True,close_fds=True)
print(json.dumps({'pid':p.pid}))
