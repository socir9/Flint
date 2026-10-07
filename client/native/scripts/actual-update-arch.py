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
parser.add_argument('--private-policy',type=Path)
parser.add_argument('--prepare-only',action='store_true')
parser.add_argument('--synthetic-pair',action='store_true',help='Fixture-only current-source N/N+1 protocol regression')
parser.add_argument('--installer-feed-isolation',action='store_true',help='Ghostdrive companion package preparation only; no production requests')
parser.add_argument('--prebuilt-series')
parser.add_argument('--companion-series')
parser.add_argument('--published-series')
args = parser.parse_args()
if args.synthetic_pair and any((args.private_policy,args.prebuilt_series,args.companion_series,
                               args.published_series,args.installer_feed_isolation)):
    raise RuntimeError('--synthetic-pair is fixture-only; private and prebuilt acceptance are separate')
if args.private_policy:
    policy=args.private_policy.resolve()
    if not policy.is_relative_to(root):raise RuntimeError('Guest receives public policy only from the owned source mount')
source_head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
source_status=subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
if args.require_clean_source and source_status:
    raise RuntimeError('Final actual updater acceptance requires a clean committed host source tree')
target = os.environ.get('ORBITCHAT_NATIVE_TARGET_VOLUME', 'orbitchat-rust-ci-target-pr121-20261004')
cargo = os.environ.get('ORBITCHAT_NATIVE_CARGO_VOLUME', 'orbitchat-rust-ci-cargo-pr121-20261004')
for value in [target, cargo]:
    if not re.fullmatch(r'orbitchat-rust-ci-[a-z0-9-]+', value):
        raise RuntimeError('Only explicitly owned native CI volumes are accepted')
container_name = 'orbitchat-actual-updater-' + secrets.token_hex(6)
build_jobs=os.environ.get('ORBITCHAT_ARCH_BUILD_JOBS','1')
if not re.fullmatch(r'[1-9][0-9]*',build_jobs):raise RuntimeError('Arch build jobs must be an explicit positive number')
command = ['docker', 'run', '--name', container_name, '--init',
           '--mount', f'type=bind,source={root},target=/workspace',
           '--mount', f'type=volume,source={target},target=/build',
           '--mount', f'type=volume,source={cargo},target=/cargo',
           '-w', '/workspace/client/native', '-e', 'CARGO_TARGET_DIR=/build', '-e', 'CARGO_HOME=/cargo',
           '-e', 'CARGO_BUILD_JOBS='+build_jobs, '-e', 'CC=clang', '-e', 'CXX=clang++',
           '-e', 'DISABLE_TELEMETRY=1', '-e', 'ORBITCHAT_ISOLATED_UPDATER=1',
           '-e', 'ORBITCHAT_SOURCE_SHA='+source_head, '-e', 'ORBITCHAT_SOURCE_CLEAN='+('0' if source_status else '1'),
           'orbitchat-slint-arch', 'python', 'scripts/actual-update-e2e.py', 'arch',
           '--series', args.series, '--profile', args.profile, '--cases', args.cases]
if args.require_clean_source:command.append('--require-clean-source')
if args.private_policy:command+=['--private-policy','/workspace/'+policy.relative_to(root).as_posix()]
if args.prepare_only:command.append('--prepare-only')
if args.synthetic_pair:command.append('--synthetic-pair')
if args.installer_feed_isolation:
    if not args.prepare_only:raise RuntimeError('Arch Ghostdrive isolation only prepares companion packages')
    command.append('--installer-feed-isolation')
for name in ['prebuilt-series','companion-series','published-series']:
    value=getattr(args,name.replace('-','_'))
    if value:command+=['--'+name,value]
private_input=None
if args.private_policy and not args.prepare_only:
    if not args.prebuilt_series or not args.published_series:raise RuntimeError('Private guest signing key is prohibited during builds; prepare genuine packages first')
    provider=os.environ.get('ORBITCHAT_PRIVATE_KEY_PROVIDER')
    if not provider:raise RuntimeError('Actual private metadata provider required')
    provider_env={k:v for k,v in os.environ.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']}
    private_input=subprocess.check_output(['pwsh','-NoProfile','-NonInteractive','-File',str(root/'client/native/scripts/private-release-material.ps1'),'-Action','emit-key','-Directory',provider],env=provider_env).strip()
    command.insert(2,'-i');command.append('--private-key-stdin')
try:
    result = subprocess.run(command, cwd=root,input=private_input)
    private_input=None
    if (subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()!=source_head
            or (args.require_clean_source and subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip())):
        raise RuntimeError('Host source changed during actual Arch acceptance')
finally:
    # Randomized name belongs to this invocation; preserve all shared volumes.
    subprocess.run(['docker', 'rm', '-f', container_name], stdout=subprocess.DEVNULL, check=True)
raise SystemExit(result.returncode)
