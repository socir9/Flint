"""Repeat the final native matrix locally, preserving each run and its source SHA."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
from package_receipt import current_package

native = Path(__file__).resolve().parents[1]
repository = native.parent.parent
parser = argparse.ArgumentParser()
parser.add_argument('platform', choices=['windows', 'arch', 'integration'])
parser.add_argument('run', type=int, choices=[1, 2])
parser.add_argument('--series', required=True, help='New native/artifacts directory; historical runs cannot be overwritten')
args = parser.parse_args()
if os.environ.get('GITHUB_ACTIONS') == 'true':
    raise SystemExit('This driver is local-only; hosted execution is prohibited')
series = (native / 'artifacts' / args.series).resolve()
if not series.is_relative_to((native / 'artifacts').resolve()):
    raise SystemExit('Evidence must remain under native/artifacts')
if subprocess.check_output(['git', 'status', '--porcelain'], cwd=repository, text=True).strip():
    raise SystemExit('Final validation requires a clean committed source tree')
head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=repository, text=True).strip()
arch_image = os.environ.get('ORBITCHAT_NATIVE_ARCH_IMAGE', 'orbitchat-slint-arch')
image_id = subprocess.check_output(['docker','image','inspect',arch_image,'--format','{{.Id}}'], text=True).strip() if args.platform in {'arch','integration'} else None
report = series / f'{args.platform}-{args.run}'
report.mkdir(parents=True, exist_ok=False)
env = os.environ.copy()
env.update(DISABLE_TELEMETRY='1', CARGO_INCREMENTAL='0', CARGO_PROFILE_DEV_DEBUG='0',
           CARGO_PROFILE_TEST_DEBUG='0', CARGO_BUILD_JOBS='1', ORBITCHAT_SOURCE_SHA=head,
           ORBITCHAT_NATIVE_PROFILE='release', ORBITCHAT_NATIVE_VERIFY='all')
# Respect explicitly owned caller caches. Defaults never mutate a prior task's
# historical target, and candidates from different source commits stay separate.
env.setdefault('ORBITCHAT_NATIVE_TARGET_VOLUME', 'orbitchat-rust-ci-target-' + head[:12])
env.setdefault('ORBITCHAT_NATIVE_CARGO_VOLUME', 'orbitchat-rust-ci-cargo-v1')
for name in list(env):
    if name.startswith('ORBITCHAT_BENCHMARK_'):
        del env[name]
checks = []


def run(command, cwd, suite=None):
    current = env.copy()
    if suite:
        current['ORBITCHAT_EVIDENCE_SUITE'] = suite
    log_name = f'{len(checks) + 1:02d}.log'
    started = time.monotonic()
    print(f'RUN {args.platform} {args.run}: ' + ' '.join(command), flush=True)
    with (report / log_name).open('w', encoding='utf-8') as log:
        result = subprocess.run(command, cwd=cwd, env=current, stdout=log, stderr=subprocess.STDOUT)
    checks.append({'command': command, 'cwd': str(cwd), 'exit_code': result.returncode,
                   'seconds': round(time.monotonic() - started, 3), 'log': log_name})
    (report / 'manifest.json').write_text(json.dumps({'source': 'local-process', 'head': head,
        'platform': args.platform, 'run': args.run, 'arch_image_id': image_id, 'source_tree': 'clean committed tree', 'checks': checks}, indent=2), encoding='utf-8')
    print(f'EXIT {result.returncode}: {log_name}', flush=True)
    if result.returncode:
        raise SystemExit(result.returncode)
    if subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=repository, text=True).strip() != head:
        raise SystemExit('Source HEAD changed during validation')
    if subprocess.check_output(['git', 'status', '--porcelain'], cwd=repository, text=True).strip():
        raise SystemExit('Tracked/untracked source changed during validation')


# Packages are build outputs, but keep a copy before the producer replaces one.
distribution = native / 'artifacts/distribution'
if distribution.exists():
    for package in distribution.rglob('*'):
        if package.is_file() and (package.suffix == '.zip' or package.name.endswith('.pkg.tar.zst')):
            destination = report / 'previous-packages' / package.relative_to(distribution)
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(package, destination)

evidence = str(repository / '.github/scripts/test-evidence.mjs')
if args.platform == 'windows':
    for name, suite, command in [
        ('windows-rust.json', 'native-quality-runtime', ['pwsh', '-NoProfile', '-File', 'scripts/verify-windows.ps1']),
        ('windows-rust-package.json', 'native-package', ['python', 'scripts/package.py', 'windows']),
        ('windows-rust-portable.json', 'native-installed-start', ['python', 'scripts/verify-windows-package.py']),
        ('windows-rust-api.json', 'native-api-rtc', ['pwsh', '-NoProfile', '-File', 'scripts/verify-windows-api.ps1'])]:
        run(['node', evidence, 'run', 'artifacts/evidence/' + name, '--', *command], native, suite)
    package = current_package(distribution / 'windows', 'windows')
    run(['python', 'scripts/audit-runtime-package.py', str(package), '--output', str(report / 'runtime-audit.json')], native)
    run(['python', 'scripts/prepare-ci-artifact.py', 'windows'], native)
elif args.platform == 'arch':
    run(['node', evidence, 'run', 'client/native/artifacts/evidence/arch-platform.json', '--',
         'python', 'client/native/scripts/run-arch-ci.py'], repository, 'native-platform')
    run(['python', 'client/native/scripts/prepare-ci-artifact.py', 'arch'], repository)
else:
    run(['docker', 'compose', '--env-file', '.env.example', '-f', 'compose.yaml', '-f', 'compose.test.yaml',
         'config', '--quiet'], repository)
    run(['node', 'client/scripts/generate-contracts.mjs', '--check'], repository)
    run(['node', evidence, 'run', str(report / 'integration-process.json'), '--',
         'python', 'client/native/scripts/verify-ci-backend.py'], repository, 'real-service-integration')
if args.platform in {'windows', 'arch'}:
    shutil.copytree(native / 'artifacts/ci-upload' / args.platform, report / 'package-and-evidence')
    shutil.copytree(native / 'artifacts/evidence', report / 'inner-evidence')
print(f'PASS local matrix {args.platform} {args.run} SHA {head}', flush=True)
