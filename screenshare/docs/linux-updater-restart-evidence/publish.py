from pathlib import Path
import ctypes,hashlib,json,os,shutil,stat,uuid
task=Path('/home/scr/flint-updater-restart-20261012')
root=task/'source/screenshare/artifacts/updater-restart'
source=json.loads((root/'SOURCE.json').read_bytes())
assert source['result']=='PASS' and source['helper_source_commit']=='c6a41b293c8588bcc9908a1fdbde54c82d52816f'
package=root/'package'/source['artifact']
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
assert package.stat().st_size==source['bytes'] and sha(package)==source['sha256']
feed=Path('/var/www/html/orbitchat-native')
pointers=[feed/'native-update-manifest.json',feed/'android/mobile-update-manifest.json']
before=[p.read_bytes() for p in pointers]
parent=feed/'arch';target=parent/'0.2.9-3'
assert parent.resolve()==parent and parent.stat().st_uid==0 and not target.exists()
web=os.open('/var/www/html',os.O_DIRECTORY|os.O_NOFOLLOW)
ownership=os.fstat(web)
assert (ownership.st_uid,ownership.st_gid,stat.S_IMODE(ownership.st_mode))==(1000,1001,0o755)
try:
 os.fchown(web,0,ownership.st_gid)
 pending=parent/('.updater-restart-'+uuid.uuid4().hex);pending.mkdir(mode=0o755)
 for src in [package,root/'SOURCE.json']:
  with src.open('rb') as incoming,(pending/src.name).open('xb') as out:
   shutil.copyfileobj(incoming,out,1024*1024);out.flush();os.fsync(out.fileno())
  os.chmod(pending/src.name,0o644)
 assert sha(pending/package.name)==source['sha256']
 sums=''.join(sha(p)+'  '+p.name+'\n' for p in sorted(pending.iterdir()))
 with (pending/'SHA256SUMS.txt').open('x') as f:f.write(sums);f.flush();os.fsync(f.fileno())
 os.chmod(pending/'SHA256SUMS.txt',0o644)
 fd=os.open(pending,os.O_DIRECTORY);os.fsync(fd);os.close(fd)
 rename=ctypes.CDLL(None,use_errno=True).renameat2
 rename.argtypes=[ctypes.c_int,ctypes.c_char_p,ctypes.c_int,ctypes.c_char_p,ctypes.c_uint]
 if rename(-100,os.fsencode(pending),-100,os.fsencode(target),1):raise OSError(ctypes.get_errno(),'Immutable target appeared')
 fd=os.open(parent,os.O_DIRECTORY);os.fsync(fd);os.close(fd)
finally:
 os.fchown(web,ownership.st_uid,ownership.st_gid);os.close(web)
after=os.stat('/var/www/html')
assert (after.st_uid,after.st_gid,after.st_mode,after.st_ino)==(ownership.st_uid,ownership.st_gid,ownership.st_mode,ownership.st_ino)
assert [p.read_bytes() for p in pointers]==before
result={'result':'PASS','feed_pointers_unchanged':True,'web_parent_restored':True,'url':'https://ghostdrive.zapto.org/native/arch/0.2.9-3/','files':{p.name:{'bytes':p.stat().st_size,'sha256':sha(p)} for p in sorted(target.iterdir())}}
(task/'publication.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result))
