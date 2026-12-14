from pathlib import Path,PurePosixPath
import hashlib,json,os,tarfile,sys
TASK=Path('/home/scr/flint-release-0.2.22')
EXT={'.rs','.slint','.kt','.java','.ts','.tsx','.js','.mjs','.py','.css','.gradle'}
KEEP={'target','build','artifacts','cache','cargo','.git','.gradle','node_modules','docs','profiles','credentials','sessions'}
def sha(path):
    digest=hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda:stream.read(1024*1024),b''):digest.update(block)
    return digest.hexdigest()
def scoped(path):
    assert path.is_absolute() and path.resolve()==path and not path.is_symlink()
    assert path.is_relative_to('/opt/orbitchat/client') or (path.is_relative_to('/home/scr') and path.parts[3].startswith(('flint-','orbitchat-client-upload-')))
def inventory():
    previous=json.loads((TASK/'client-cleanup-preview.json').read_bytes());roots={Path(t['path']).parent for t in previous['targets']};targets=set()
    for root in roots:
        for current,dirs,files in os.walk(root):
            dirs[:]=[d for d in dirs if d not in KEEP and 'evidence' not in d and not (Path(current)/d).is_symlink()]
            for name in files:
                path=Path(current)/name
                if path.suffix in EXT and not path.is_symlink():targets.add(path)
    for top in Path('/home/scr').iterdir():
        if not top.is_dir() or top.is_symlink() or not top.name.startswith(('flint-','orbitchat-client-upload-')):continue
        for path in top.glob('*source*.tar*'):
            if path.name=='client-source-cleanup-additional.tar.gz':continue
            if not path.is_file() or path.is_symlink():continue
            try:
                with tarfile.open(path,'r:*') as archive:members=archive.getmembers()
            except tarfile.TarError:continue
            if any('server' in PurePosixPath(m.name).parts for m in members):continue
            if any(m.name.endswith(('.exe','.apk','.so','.pkg.tar.zst')) for m in members):continue
            if any(m.isfile() and PurePosixPath(m.name).suffix in EXT and any(p in ('screenshare','client') for p in PurePosixPath(m.name).parts) for m in members):targets.add(path)
    result=[]
    for path in sorted(targets):
        scoped(path);info=path.stat();result.append({'path':str(path),'bytes':info.st_size,'inode':info.st_ino,'device':info.st_dev})
    return result
if sys.argv[1]=='verify':
    remaining=inventory();print(json.dumps({'remaining_source_files_or_archives':len(remaining)}));assert not remaining
elif sys.argv[1]=='prepare':
    targets=inventory();archive=TASK/'client-source-cleanup-additional.tar.gz';assert not archive.exists()
    with tarfile.open(archive,'w:gz') as output:
        for target in targets:output.add(target['path'],arcname=target['path'].lstrip('/'),recursive=False)
    result={'targets':targets,'bytes':sum(t['bytes'] for t in targets),'archive_sha256':sha(archive)}
    (TASK/'client-cleanup-additional-preview.json').write_text(json.dumps(result,indent=2));print(json.dumps({'targets':len(targets),'bytes':result['bytes'],'backup_sha256':result['archive_sha256']}))
elif sys.argv[1]=='remove':
    saved=json.loads((TASK/'client-cleanup-additional-preview.json').read_bytes());assert saved['archive_sha256']==sys.argv[2] and sha(TASK/'client-source-cleanup-additional.tar.gz')==sys.argv[2]
    assert saved['targets']==inventory(),'Source inventory changed'
    for target in saved['targets']:
        path=Path(target['path']);scoped(path);assert path.stat().st_ino==target['inode'] and path.stat().st_dev==target['device'];path.unlink()
    result={'removed_files':len(saved['targets']),'removed_bytes':saved['bytes'],'local_recovery_backup_sha256':sys.argv[2],'remaining_source_files':len(inventory())}
    (TASK/'client-cleanup-additional-result.json').write_text(json.dumps(result,indent=2));print(json.dumps(result))
else:raise SystemExit('prepare or remove required')
