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

task = Path('/home/scr/flint-audio-0.2.9-20261012/bundle')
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
    target = parent / '0.2.9'
    if target.exists():
        directory(target)
        assert set(p.name for p in target.iterdir()) == set(names.values())
        for source, destination in names.items():
            assert digest(target/destination) == configuration['files'][source]['sha256']
        return target
    pending = parent / ('.flint-0.2.9-' + uuid.uuid4().hex)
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
lock = os.open(feed/'.extras-publication.lock', os.O_CREAT|os.O_RDWR|os.O_NOFOLLOW, 0o600)
try:
    fcntl.flock(lock, fcntl.LOCK_EX|fcntl.LOCK_NB)
    assert digest(feed/'native-update-manifest.json') == configuration['native_sha256']
    arch = immutable(directory(feed/'arch'), {'flint-chat-0.2.9-2-x86_64.pkg.tar.zst':'flint-chat-0.2.9-2-x86_64.pkg.tar.zst'})
    downloads = immutable(directory(feed/'downloads'), {'download-index.html':'index.html', 'SHA256SUMS.txt':'SHA256SUMS.txt', 'SOURCE.json':'SOURCE.json'})
finally:
    os.close(lock)
print(json.dumps({'result':'PASS','release':'0.2.9','download_page':str(downloads),'android_feed_unchanged':True}))
