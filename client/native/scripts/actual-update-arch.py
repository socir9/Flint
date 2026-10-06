"""Run actual-update-e2e.py only in a fresh owned headless Arch guest."""
import argparse
import os
from pathlib import Path
import re
import secrets
import subprocess

root = Path(__file__).resolve().parents[3]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--series', required=True)
parser.add_argument('--profile', choices=['debug', 'release'], default='debug')
parser.add_argument('--require-clean-source',action='store_true')
parser.add_argument('--cases', default='valid,tampered-artifact,bad-hash,bad-signature,feed-down,incomplete-stage,helper-failure,restart-failure,locked-files,interruption')
args = parser.parse_args()
source_head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
source_status=subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
if args.require_clean_source and source_status:
    raise RuntimeError('Final actual updater acceptance requires a clean committed host source tree')
target = os.environ.get('ORBITCHAT_NATIVE_TARGET_VOLUME', 'orbitchat-rust-ci-target-pr121-20261004')
cargo = os.environ.get('ORBITCHAT_NATIVE_CARGO_VOLUME', 'orbitchat-rust-ci-cargo-pr121-20261004')
for value in [target, cargo]:
    if not re.fullmatch(r'orbitchat-rust-ci-[a-z0-9-]+', value):
        raise RuntimeError('Only explicitly owned native CI volumes are accepted')
name = 'orbitchat-actual-updater-' + secrets.token_hex(6)
command = ['docker', 'run', '--name', name, '--init',
           '--mount', f'type=bind,source={root},target=/workspace',
           '--mount', f'type=volume,source={target},target=/build',
           '--mount', f'type=volume,source={cargo},target=/cargo',
           '-w', '/workspace/client/native', '-e', 'CARGO_TARGET_DIR=/build', '-e', 'CARGO_HOME=/cargo',
           '-e', 'CARGO_BUILD_JOBS=1', '-e', 'CC=clang', '-e', 'CXX=clang++',
           '-e', 'DISABLE_TELEMETRY=1', '-e', 'ORBITCHAT_ISOLATED_UPDATER=1',
           '-e', 'ORBITCHAT_SOURCE_SHA='+source_head, '-e', 'ORBITCHAT_SOURCE_CLEAN='+('0' if source_status else '1'),
           'orbitchat-slint-arch', 'python', 'scripts/actual-update-e2e.py', 'arch',
           '--series', args.series, '--profile', args.profile, '--cases', args.cases]
if args.require_clean_source:command.append('--require-clean-source')
try:
    result = subprocess.run(command, cwd=root)
    if (subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()!=source_head
            or (args.require_clean_source and subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip())):
        raise RuntimeError('Host source changed during actual Arch acceptance')
finally:
    # Randomized name belongs to this invocation; preserve all shared volumes.
    subprocess.run(['docker', 'rm', '-f', name], stdout=subprocess.DEVNULL, check=True)
raise SystemExit(result.returncode)
