#!/usr/bin/env python3
try:
    import fcntl
except ImportError:  # pragma: no cover - the publisher runs on Linux
    fcntl = None
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile

STAGING = Path(os.environ.get('FLINT_NATIVE_STAGING_ROOT', '/srv/flint-publisher-staging/native'))
FEED = Path(os.environ.get('FLINT_NATIVE_FEED', '/var/www/html/orbitchat-native/flint'))
STATE = Path(os.environ.get('FLINT_NATIVE_STATE', '/var/lib/flint-publisher/release-state.json'))
ORIGIN = 'https://ghostdrive.zapto.org/native/flint/'
KEY_ID = 'orbitchat-private-20261006'
SEMVER = re.compile(r'^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as f:
        for block in iter(lambda: f.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def ordinary(path):
    return path.is_file() and not path.is_symlink() and path.stat().st_nlink == 1


def load_manifest(path):
    if not ordinary(path) or path.stat().st_size > 128 * 1024:
        raise ValueError('manifest is missing or unsafe')
    value = json.loads(path.read_text(encoding='utf-8'))
    payload = value.get('payload')
    if value.get('keyId') != KEY_ID or not isinstance(payload, dict) or not value.get('signature'):
        raise ValueError('manifest trust envelope is invalid')
    version = payload.get('releaseVersion')
    if not isinstance(version, str) or not SEMVER.fullmatch(version):
        raise ValueError('manifest version is invalid')
    artifacts = payload.get('artifacts')
    if not isinstance(artifacts, dict) or set(artifacts) != {'windows-zip', 'linux-pacman'}:
        raise ValueError('native distribution set is invalid')
    checked = []
    for kind, artifact in artifacts.items():
        if not isinstance(artifact, dict):
            raise ValueError('artifact metadata is invalid')
        url = artifact.get('url')
        name = Path(url.rsplit('/', 1)[-1]) if isinstance(url, str) else None
        if not isinstance(url, str) or not url.startswith(f'{ORIGIN}releases/{version}/') or name is None or name.name != url.rsplit('/', 1)[-1]:
            raise ValueError('artifact URL is outside the reviewed feed')
        if artifact.get('sha256') and not re.fullmatch(r'[0-9a-f]{64}', artifact['sha256']):
            raise ValueError('artifact SHA-256 is invalid')
        if not isinstance(artifact.get('size'), int) or artifact['size'] <= 0:
            raise ValueError('artifact size is invalid')
        checked.append((kind, name.name, artifact))
    return value, version, checked


def copy_immutable(source, target, expected_sha, expected_size):
    if target.exists():
        if not ordinary(target) or target.stat().st_size != expected_size or digest(target) != expected_sha:
            raise ValueError(f'published file conflicts with existing {target.name}')
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    temp = target.with_name(f'.{target.name}.{os.getpid()}.tmp')
    with source.open('rb') as src, temp.open('xb') as dst:
        shutil.copyfileobj(src, dst, 1024 * 1024)
        dst.flush()
        os.fsync(dst.fileno())
    os.chmod(temp, 0o644)
    os.replace(temp, target)


def load_state():
    if not STATE.exists():
        return {'platforms': {}}
    value = json.loads(STATE.read_text(encoding='utf-8'))
    if not isinstance(value, dict) or not isinstance(value.get('platforms', {}), dict):
        raise ValueError('release state is invalid')
    return value


def save_state(value):
    STATE.parent.mkdir(parents=True, exist_ok=True)
    temp = STATE.with_name(f'.{STATE.name}.{os.getpid()}.tmp')
    temp.write_text(json.dumps(value, separators=(',', ':')), encoding='utf-8')
    os.chmod(temp, 0o644)
    os.replace(temp, STATE)


def main():
    if fcntl is None:
        raise RuntimeError('publisher requires Linux file locking')
    if len(sys.argv) != 1:
        raise SystemExit('publisher accepts no arguments')
    manifest_path = STAGING / 'native-update-manifest.json'
    manifest, version, artifacts = load_manifest(manifest_path)
    sha_file = STAGING / 'release-sha.txt'
    release_sha = sha_file.read_text(encoding='ascii').strip() if ordinary(sha_file) else ''
    if not re.fullmatch(r'[0-9a-f]{40}', release_sha):
        raise ValueError('release SHA handoff is invalid')
    state = load_state()
    desktop = state['platforms'].setdefault('desktop', {})
    if release_sha in desktop:
        print(json.dumps({'status': 'duplicate', 'platform': 'desktop', 'release_sha': release_sha,
                          'version': desktop[release_sha].get('version')}))
        return
    STAGING.resolve().relative_to(Path('/srv/flint-publisher-staging').resolve())
    FEED.mkdir(parents=True, exist_ok=True)
    lock_path = FEED / '.publication.lock'
    with lock_path.open('a+b') as lock:
        fcntl.flock(lock.fileno(), fcntl.LOCK_EX)
        history = FEED / 'metadata-history'
        history.mkdir(mode=0o755, exist_ok=True)
        current = FEED / 'native-update-manifest.json'
        if current.exists():
            old = json.loads(current.read_text(encoding='utf-8'))
            old_version = old.get('payload', {}).get('releaseVersion', 'unknown')
            old_digest = digest(current)
            history_name = history / f'before-{old_version}-{old_digest}.json'
            if not history_name.exists():
                shutil.copy2(current, history_name)
                os.chmod(history_name, 0o644)
        release_dir = FEED / 'releases' / version
        release_dir.mkdir(parents=True, exist_ok=True)
        for kind, name, artifact in artifacts:
            source = STAGING / name
            if not ordinary(source) or source.stat().st_size != artifact['size'] or digest(source) != artifact['sha256']:
                raise ValueError(f'{kind} candidate does not match manifest')
            copy_immutable(source, release_dir / name, artifact['sha256'], artifact['size'])
        temp = FEED / f'.native-update-manifest.{os.getpid()}.tmp'
        temp.write_bytes(json.dumps(manifest, separators=(',', ':')).encode('utf-8'))
        with temp.open('rb') as f:
            os.fsync(f.fileno())
        os.chmod(temp, 0o644)
        os.replace(temp, current)
        desktop[release_sha] = {'version': version, 'manifest_sha256': digest(current)}
        save_state(state)
        print(json.dumps({'status': 'published', 'version': version, 'release_sha': release_sha, 'manifest_sha256': digest(current)}))


if __name__ == '__main__':
    try:
        main()
    except Exception as exc:
        print(json.dumps({'status': 'error', 'message': str(exc)}), file=sys.stderr)
        raise SystemExit(1)
