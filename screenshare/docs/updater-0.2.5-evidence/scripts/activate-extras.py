"""Task-bound immutable Android/Arch/download publication; no credentials."""
from pathlib import Path
import ctypes
import fcntl
import hashlib
import json
import os
import shutil
import stat
import uuid

task = Path('/home/scr/flint-bundle-0.2.5-273f5c9-20261011')
configuration = json.loads((task / 'extras-config.json').read_bytes())
feed = Path('/var/www/html/orbitchat-native')
stage = task / 'extras'

def regular(path):
    assert path.resolve() == path and not path.is_symlink(), str(path)
    info = path.stat()
    assert stat.S_ISREG(info.st_mode) and info.st_nlink == 1, str(path)
    return path

def digest(path):
    value = hashlib.sha256()
    with regular(path).open('rb') as source:
        for chunk in iter(lambda:source.read(1024*1024), b''):
            value.update(chunk)
    return value.hexdigest()

def directory(path):
    assert path.resolve() == path and path.is_dir() and path.stat().st_uid == 0
    return path

def sync_directory(path):
    fd = os.open(path, os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
    try: os.fsync(fd)
    finally: os.close(fd)

def immutable(parent, names):
    directory(parent)
    target = parent / '0.2.5'
    if target.exists():
        directory(target)
        assert set(p.name for p in target.iterdir()) == set(names.values())
        for source, destination in names.items():
            assert digest(target/destination) == configuration['files'][source]['sha256']
        return target
    pending = parent / ('.flint-0.2.5-' + uuid.uuid4().hex)
    pending.mkdir(mode=0o755)
    for source, destination in names.items():
        with regular(stage/source).open('rb') as incoming, (pending/destination).open('xb') as outgoing:
            shutil.copyfileobj(incoming, outgoing, 1024*1024)
            outgoing.flush(); os.fsync(outgoing.fileno())
        os.chmod(pending/destination, 0o644)
        assert digest(pending/destination) == configuration['files'][source]['sha256']
    sync_directory(pending)
    libc = ctypes.CDLL(None, use_errno=True)
    rename = libc.renameat2
    rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(-100, os.fsencode(pending), -100, os.fsencode(target), 1):
        raise OSError(ctypes.get_errno(), 'Immutable destination appeared')
    sync_directory(parent)
    return target

directory(feed)
assert digest(feed/'native-update-manifest.json') == configuration['native_sha256']
for name, expected in configuration['files'].items():
    assert regular(stage/name).stat().st_size == expected['bytes']
    assert digest(stage/name) == expected['sha256']
android = directory(feed/'android')
pointer = android/'mobile-update-manifest.json'
old = regular(pointer).read_bytes()
assert hashlib.sha256(old).hexdigest() == configuration['android_before_sha256']
previous = json.loads(old)
candidate = json.loads(regular(stage/'mobile-update-manifest.json').read_bytes())
assert previous['version'] == '0.2.4' and previous['version_code'] == 20204
assert candidate['version'] == '0.2.5' and candidate['version_code'] == 20205
assert candidate['package'] == previous['package'] == 'dev.flint'
assert candidate['apk_signer_sha256'] == previous['apk_signer_sha256']
assert candidate['url'] == 'https://ghostdrive.zapto.org/native/android/releases/0.2.5/Flint-0.2.5-arm64.apk'
assert candidate['bytes'] == configuration['files']['Flint-0.2.5-arm64.apk']['bytes']
assert candidate['sha256'] == configuration['files']['Flint-0.2.5-arm64.apk']['sha256']
lock = os.open(android/'.publication.lock', os.O_CREAT|os.O_RDWR|os.O_NOFOLLOW, 0o600)
try:
    fcntl.flock(lock, fcntl.LOCK_EX|fcntl.LOCK_NB)
    assert digest(pointer) == configuration['android_before_sha256']
    assert digest(feed/'native-update-manifest.json') == configuration['native_sha256']
    assert (android/'releases/0.2.4/mobile-update-manifest.json').read_bytes() == old
    release = immutable(directory(android/'releases'), {'Flint-0.2.5-arm64.apk':'Flint-0.2.5-arm64.apk', 'mobile-update-manifest.json':'mobile-update-manifest.json'})
    arch = immutable(directory(feed/'arch'), {'flint-chat-0.2.5-1-x86_64.pkg.tar.zst':'flint-chat-0.2.5-1-x86_64.pkg.tar.zst'})
    downloads = immutable(directory(feed/'downloads'), {'download-index.html':'index.html', 'SHA256SUMS.txt':'SHA256SUMS.txt'})
    history = directory(android/'metadata-history')
    backup = history/(configuration['android_before_sha256']+'.json')
    if backup.exists(): assert backup.read_bytes() == old
    else:
        with backup.open('xb') as output:
            output.write(old); output.flush(); os.fsync(output.fileno())
        os.chmod(backup, 0o644)
    pending = android/('.mobile-manifest-'+uuid.uuid4().hex)
    with pending.open('xb') as output:
        output.write((stage/'mobile-update-manifest.json').read_bytes()); output.flush(); os.fsync(output.fileno())
    os.chmod(pending, 0o644)
    assert digest(pointer) == configuration['android_before_sha256']
    os.replace(pending, pointer); sync_directory(android)
finally:
    os.close(lock)
print(json.dumps({'result':'PASS', 'release':'0.2.5', 'android_previous':'0.2.4',
                  'android_manifest_sha256':digest(pointer), 'owners':'root:root',
                  'old_versions_retained':True, 'download_page':str(downloads)}))
