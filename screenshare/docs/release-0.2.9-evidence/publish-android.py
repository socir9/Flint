from pathlib import Path
import ctypes,fcntl,hashlib,json,os,shutil,stat,uuid
task=Path('/home/scr/flint-audio-0.2.9-20261012/android')
feed=Path('/var/www/html/orbitchat-native')
stage=task/'stage'
configuration=json.loads((task/'publication-config.json').read_bytes())
def regular(p):
 assert p.resolve()==p and not p.is_symlink()
 s=p.stat();assert stat.S_ISREG(s.st_mode) and s.st_nlink==1
 return p
def digest(p):
 return hashlib.file_digest(regular(p).open('rb'),'sha256').hexdigest()
def directory(p):
 assert p.resolve()==p and p.is_dir() and p.stat().st_uid==0
 return p
def sync(p):
 fd=os.open(p,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
 try:os.fsync(fd)
 finally:os.close(fd)
def write_new(p,data):
 with p.open('xb') as out:out.write(data);out.flush();os.fsync(out.fileno())
 os.chmod(p,0o644)
def publish():
 directory(feed);android=directory(feed/'android')
 pointer=android/'mobile-update-manifest.json'
 old=regular(pointer).read_bytes()
 assert hashlib.sha256(old).hexdigest()==configuration['android_before_sha256']
 before=json.loads(old)
 candidate_bytes=regular(stage/'mobile-update-manifest.json').read_bytes()
 candidate=json.loads(candidate_bytes)
 assert before['version']=='0.2.8' and before['version_code']==20208
 assert candidate['version']=='0.2.9' and candidate['version_code']==20209
 for field in ['schema','package','abi','min_sdk','apk_signer_sha256']:assert before[field]==candidate[field]
 assert candidate['url']=='https://ghostdrive.zapto.org/native/android/releases/0.2.9/Flint-0.2.9-arm64.apk'
 assert candidate['sha256']==configuration['files']['Flint-0.2.9-arm64.apk']['sha256']
 assert candidate['bytes']==configuration['files']['Flint-0.2.9-arm64.apk']['bytes']
 assert json.loads(regular(stage/'SOURCE.json').read_bytes())['source_commit']==configuration['source_commit']=='0ffaec1d183b904dcc8ce57bf9a615d75a3d4419'
 for name,v in configuration['files'].items():
  assert regular(stage/name).stat().st_size==v['bytes'] and digest(stage/name)==v['sha256']
 native_before=regular(feed/'native-update-manifest.json').read_bytes()
 assert hashlib.sha256(native_before).hexdigest()==configuration['native_before_sha256']
 assert (android/'releases/0.2.8/mobile-update-manifest.json').read_bytes()==old
 lock=os.open(android/'.publication.lock',os.O_CREAT|os.O_RDWR|os.O_NOFOLLOW,0o600)
 try:
  fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
  assert digest(pointer)==configuration['android_before_sha256']
  parent=directory(android/'releases');target=parent/'0.2.9'
  assert not target.exists()
  pending=parent/('.flint-0.2.9-'+uuid.uuid4().hex);pending.mkdir(mode=0o755)
  for name in configuration['files']:
   with regular(stage/name).open('rb') as incoming,(pending/name).open('xb') as outgoing:
    shutil.copyfileobj(incoming,outgoing,1024*1024);outgoing.flush();os.fsync(outgoing.fileno())
   os.chmod(pending/name,0o644)
   assert digest(pending/name)==configuration['files'][name]['sha256']
  sync(pending)
  rename=ctypes.CDLL(None,use_errno=True).renameat2
  rename.argtypes=[ctypes.c_int,ctypes.c_char_p,ctypes.c_int,ctypes.c_char_p,ctypes.c_uint]
  rename.restype=ctypes.c_int
  if rename(-100,os.fsencode(pending),-100,os.fsencode(target),1):raise OSError(ctypes.get_errno(),'Immutable destination appeared')
  sync(parent)
  history=directory(android/'metadata-history');backup=history/(configuration['android_before_sha256']+'.json')
  if backup.exists():assert backup.read_bytes()==old
  else:write_new(backup,old);sync(history)
  pointer_stage=android/('.mobile-manifest-'+uuid.uuid4().hex)
  write_new(pointer_stage,candidate_bytes)
  assert digest(pointer)==configuration['android_before_sha256']
  assert regular(feed/'native-update-manifest.json').read_bytes()==native_before
  os.replace(pointer_stage,pointer);sync(android)
  assert regular(feed/'native-update-manifest.json').read_bytes()==native_before
  return {'result':'PASS','version':'0.2.9','version_code':20209,'source_commit':configuration['source_commit'],'previous_0.2.8_retained':True,'native_feed_unchanged':True,'manifest_sha256':digest(pointer)}
 finally:
  os.close(lock)
fd=os.open('/var/www/html',os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
before=os.fstat(fd)
assert (before.st_uid,before.st_gid,stat.S_IMODE(before.st_mode))==(1000,1001,0o755)
try:
 os.fchown(fd,0,before.st_gid);assert os.stat('/var/www/html').st_ino==before.st_ino
 result=publish()
finally:
 os.fchown(fd,before.st_uid,before.st_gid);os.close(fd)
after=os.stat('/var/www/html')
assert (after.st_uid,after.st_gid,stat.S_IMODE(after.st_mode),after.st_ino)==(before.st_uid,before.st_gid,stat.S_IMODE(before.st_mode),before.st_ino)
result['web_parent_restored']=True
print(json.dumps(result))
