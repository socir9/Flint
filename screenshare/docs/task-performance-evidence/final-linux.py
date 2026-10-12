from pathlib import Path
import subprocess,json
task=Path('/home/scr/flint-task-performance-20261012')
cache=Path('/home/scr/flint-build-0.2.5-273f5c9-20261011')
script='''set -eu
python screenshare/scripts/headless-checks.py --target-dir /tmp/tool-cache --evidence-dir evidence workflow-linux-final -- python -m unittest discover -s screenshare/scripts -p test_task_workflow.py -v
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir evidence --release-test-reason "Prepare identical helper-only optimized comparison cache" helper-release-repair -- cargo test --release --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib linux_launcher_alias_identity_regression
touch screenshare/update-helper/src/process.rs
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir evidence --release-test-reason "Measure the same rebuilt helper regression in optimized profile" helper-release-controlled -- cargo test --release --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib linux_launcher_alias_identity_regression
touch screenshare/update-helper/src/process.rs
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir evidence helper-dev-controlled -- cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib linux_launcher_alias_identity_regression
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir evidence helper-dev-fresh -- cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib linux_launcher_alias_identity_regression
'''
cmd=['docker','run','--rm','--name','flint-task-profile-final','--label','orbitchat.task=task-performance-20261012','--network','none','--cpus','4','--memory','6g','-e','DISABLE_TELEMETRY=1','-v',str(task/'source')+':/source','-v',str(cache/'target')+':/build','-v',str(cache/'cargo')+':/cargo','-e','CARGO_HOME=/cargo','flint-release:0.2.5','sh','-c',script]
with (task/'final-linux.log').open('wb') as log:
 p=subprocess.Popen(cmd,stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT,start_new_session=True,close_fds=True)
print(json.dumps({'pid':p.pid}))
