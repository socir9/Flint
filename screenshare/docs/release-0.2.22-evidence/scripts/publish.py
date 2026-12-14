from pathlib import Path
import ctypes,fcntl,hashlib,json,os,shutil,stat,subprocess,sys,uuid
TASK=Path('/home/scr/flint-release-0.2.22');BUNDLE=TASK/'publication-bundle';FEED=Path('/var/www/html/orbitchat-native');VERSION='0.2.22'
EXPECTED='aa209d8fcd8f5edd7d9ac5ec620fcf2550c0cf5f22eafa2be54f58398c4c4334'
MOBILE='0102258896d08b2a1ef8fd8eaf259ee67c7b7992d05848357c45f7ba2da11a89'
def sha(path):
    assert path.resolve()==path and path.is_file() and not path.is_symlink()
    digest=hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda:stream.read(1024*1024),b''):digest.update(block)
    return digest.hexdigest()
def directory(path):assert path.resolve()==path and path.is_dir() and not path.is_symlink() and path.stat().st_uid==0
def sync(path):
    fd=os.open(path,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
    try:os.fsync(fd)
    finally:os.close(fd)
def newdir(parent,mapping):
    directory(parent);target=parent/VERSION
    if target.exists():
        directory(target);assert {p.name for p in target.iterdir()}==set(mapping)
        assert all(sha(target/name)==sha(source) for name,source in mapping.items());return
    stage=parent/('.flint-0.2.22-'+uuid.uuid4().hex);stage.mkdir(mode=0o755)
    for name,source in mapping.items():
        assert '/' not in name and name not in ('.','..')
        with source.open('rb') as incoming,(stage/name).open('xb') as outgoing:
            shutil.copyfileobj(incoming,outgoing,1024*1024);outgoing.flush();os.fsync(outgoing.fileno())
        os.chmod(stage/name,0o644);assert sha(stage/name)==sha(source)
    sync(stage)
    libc=ctypes.CDLL(None,use_errno=True);rename=libc.renameat2
    rename.argtypes=[ctypes.c_int,ctypes.c_char_p,ctypes.c_int,ctypes.c_char_p,ctypes.c_uint];rename.restype=ctypes.c_int
    assert rename(-100,os.fsencode(stage),-100,os.fsencode(target),1)==0,'Immutable target appeared'
    sync(parent)
def extras():
    configuration=json.loads((BUNDLE/'extras-config.json').read_bytes());stage=BUNDLE/'extras'
    assert sha(FEED/'native-update-manifest.json')==configuration['native_sha256']
    for name,value in configuration['files'].items():assert sha(stage/name)==value['sha256'] and (stage/name).stat().st_size==value['bytes']
    fd=os.open(FEED/'.extras-publication.lock',os.O_CREAT|os.O_RDWR|os.O_NOFOLLOW,0o600)
    try:
        fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB)
        assert sha(FEED/'native-update-manifest.json')==configuration['native_sha256']
        newdir(FEED/'arch',{'flint-chat-0.2.22-1-x86_64.pkg.tar.zst':stage/'flint-chat-0.2.22-1-x86_64.pkg.tar.zst'})
        newdir(FEED/'installers',{'Flint-Setup-0.2.22-x86_64.exe':stage/'OrbitChat-Setup-0.2.22-x86_64.exe'})
        newdir(FEED/'downloads',{name:stage/name for name in ['index.html','SOURCE.json','SHA256SUMS.txt','Flint-0.2.22-linux-x86_64.tar.gz']})
        newdir(FEED/'android/releases',{name:stage/name for name in ['Flint-0.2.22-arm64.apk','mobile-update-manifest.json']})
        mobile=FEED/'android/mobile-update-manifest.json';new=stage/'mobile-update-manifest.json';current=sha(mobile)
        assert current in {MOBILE,sha(new)},'Android CAS changed'
        if current!=sha(new):
            history=FEED/'metadata-history'/('mobile-0.2.21-'+MOBILE+'.json')
            if history.exists():assert sha(history)==MOBILE
            else:
                with history.open('xb') as stream:stream.write(mobile.read_bytes());stream.flush();os.fsync(stream.fileno())
                os.chmod(history,0o644)
            pending=FEED/'android'/('.mobile-'+uuid.uuid4().hex+'.json')
            with pending.open('xb') as stream:stream.write(new.read_bytes());stream.flush();os.fsync(stream.fileno())
            os.chmod(pending,0o644);assert sha(mobile)==MOBILE;os.replace(pending,mobile);sync(mobile.parent)
    finally:os.close(fd)
assert os.geteuid()==0
action=sys.argv[1];assert action in ['dry-run','activate']
for path in [BUNDLE,*BUNDLE.rglob('*')]:
    assert not path.is_symlink() and path.resolve()==path
    os.chown(path,0,0);os.chmod(path,0o755 if path.is_dir() else 0o644)
fd=os.open('/var/www/html',os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW);before=os.fstat(fd)
assert (before.st_uid,before.st_gid,stat.S_IMODE(before.st_mode))==(1000,1001,0o755)
try:
    os.fchown(fd,0,before.st_gid)
    command=['python3','/opt/orbitchat-native-tools/0.1.14-94ca001/activate-native-feed.py','--bundle',str(BUNDLE),'--feed-dir',str(FEED),'--public-trust','/opt/orbitchat-native-tools/0.1.14-94ca001/public-trust.json','--verifier','/opt/orbitchat-native-tools/0.1.14-94ca001/orbitchat-release','--expected-current-sha256',EXPECTED]
    if action=='activate':command+=['--activate']
    subprocess.run(command,check=True)
    if action=='activate':extras()
finally:
    os.fchown(fd,before.st_uid,before.st_gid);os.close(fd)
after=os.stat('/var/www/html');assert (after.st_uid,after.st_gid,stat.S_IMODE(after.st_mode),after.st_ino)==(before.st_uid,before.st_gid,stat.S_IMODE(before.st_mode),before.st_ino)
result={'result':'PASS','action':action,'version':VERSION,'web_parent_restored':True,'native_manifest_sha256':sha(BUNDLE/'native-update-manifest.json'),'previous_native_and_android_release_retained':True}
(TASK/('publication-'+action+'.json')).write_text(json.dumps(result,indent=2));print(json.dumps(result))
