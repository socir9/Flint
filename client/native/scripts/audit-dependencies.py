"""Shared cross-platform lockfile advisory gate; no fixes or ignored advisories."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time


def validate_report(kind, report):
    if kind == 'rust':
        if not re.fullmatch(r'[a-f0-9]{40}', report['database']['last-commit']):
            raise ValueError('RustSec database identity is missing')
        if report['lockfile']['dependency-count'] <= 0:
            raise ValueError('Rust dependency inventory is empty')
        settings = report['settings']
        if any(settings.get(name) != [] for name in ('ignore', 'target_os', 'target_arch')):
            raise ValueError('Advisories must not be ignored or platform-filtered')
        if settings['severity'] is not None or report.get('warnings', {}).get('unsound'):
            raise ValueError('Security findings must not be severity-filtered or unsound')
        if not {'unmaintained', 'unsound', 'notice'}.issubset(settings['informational_warnings']):
            raise ValueError('Informational advisory warnings must remain visible')
        vulnerabilities = report['vulnerabilities']
        if vulnerabilities['found'] or vulnerabilities['count'] or vulnerabilities['list']:
            raise ValueError('Rust dependency vulnerabilities remain')
    else:
        vulnerabilities = report['metadata']['vulnerabilities']
        if vulnerabilities['high'] or vulnerabilities['critical']:
            raise ValueError('High/critical npm dependency vulnerabilities remain')


def main():
    native = Path(__file__).resolve().parents[1]
    repository = native.parent.parent
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', type=Path, default=native / 'artifacts/dependency-audit')
    parser.add_argument('--database', type=Path,
                        default=Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo')) / 'advisory-db')
    args = parser.parse_args()
    output = args.output.resolve()
    if not output.is_relative_to((native / 'artifacts').resolve()):
        raise ValueError('Audit evidence must remain under native/artifacts')
    output.mkdir(parents=True, exist_ok=True)
    os.environ['DISABLE_TELEMETRY'] = '1'
    head = os.environ.get('ORBITCHAT_SOURCE_SHA', '')
    if not re.fullmatch(r'[a-f0-9]{40}', head):
        head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=repository, text=True).strip()
    versions = {}
    for name, command in [('rustsec', ['cargo-audit', '--version']), ('npm', ['npm', '--version'])]:
        versions[name] = subprocess.check_output(command, text=True).strip()
    checks = []
    jobs = [
        ('rust', native / 'Cargo.lock', ['cargo-audit', 'audit', '--file', str(native / 'Cargo.lock'),
          '--db', str(args.database / 'repository'), '--deny', 'unsound', '--json']),
        ('npm-client', repository / 'client/package-lock.json',
         ['npm', 'audit', '--prefix', str(repository / 'client'), '--package-lock-only', '--include=dev', '--audit-level=high', '--json']),
        ('npm-contracts', repository / 'client/scripts/contract-generator/package-lock.json',
         ['npm', 'audit', '--prefix', str(repository / 'client/scripts/contract-generator'), '--package-lock-only', '--include=dev', '--audit-level=high', '--json']),
    ]
    for name, lockfile, command in jobs:
        started = time.monotonic()
        result = subprocess.run(command, cwd=native, capture_output=True, text=True)
        (output / (name + '.json')).write_text(result.stdout, encoding='utf-8')
        (output / (name + '.stderr.log')).write_text(result.stderr, encoding='utf-8')
        exit_code = result.returncode
        reason = 'Actual auditor process completed'
        if not exit_code:
            try:
                validate_report('rust' if name == 'rust' else 'npm', json.loads(result.stdout))
            except (ValueError, KeyError, TypeError):
                exit_code = 1
                reason = 'Incomplete, filtered or failing advisory evidence'
        checks.append({'command': command, 'process_exit_code': result.returncode,
                       'exit_code': exit_code, 'result': 'FAIL' if exit_code else 'PASS',
                       'seconds': round(time.monotonic() - started, 3), 'reason': reason,
                       'lockfile_sha256': hashlib.sha256(lockfile.read_bytes()).hexdigest(),
                       'report': name + '.json'})
        (output / 'manifest.json').write_text(json.dumps({'source': 'local-process', 'head': head,
            'versions': versions, 'checks': checks,
            'limits': 'RustSec audits Cargo.lock; npm audits retained tool locks. Informational unmaintained warnings remain visible. Bundled C/C++ SDKs and OS packages are outside these auditors.'}, indent=2), encoding='utf-8')
        print(f'{name}: exit {exit_code}; report {output / (name + ".json")}', flush=True)
        if exit_code:
            raise SystemExit(exit_code)
    print('PASS: unfiltered RustSec and retained npm tool dependency advisory gates')


if __name__ == '__main__':
    main()
