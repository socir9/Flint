"""Inventory only OrbitChat/Flint client sources; retain binaries/cache/evidence."""
from pathlib import Path
import hashlib,json,os,shutil,subprocess,sys,tarfile

TASK=Path('/home/scr/flint-release-0.2.22')
KEEP={'target','artifacts','dist','build','release','releases','cache','cargo','.cargo','.git','.gradle','node_modules','profiles','sessions','credentials'}
SECRET_SUFFIX={'.pem','.key','.pfx','.p12','.jks','.dpapi'}

def scope(path):
    path=Path(path)
    assert path.is_absolute() and not path.is_symlink() and path.resolve()==path
    assert path!=Path('/home/scr') and path!=Path('/opt/orbitchat')
    assert path.is_relative_to('/opt/orbitchat/client') or (path.is_relative_to('/home/scr') and (path.parts[3].startswith('flint-') or path.parts[3].startswith('orbitchat-client-upload-')))

def inventory():
    roots=[Path('/opt/orbitchat/client')]
    for top in Path('/home/scr').iterdir():
        if not top.is_dir() or top.is_symlink() or not top.name.startswith(('flint-','orbitchat-client-upload-')):continue
        for current,dirs,_ in os.walk(top):
            current=Path(current)
            dirs[:]=[name for name in dirs if name not in KEEP and not (current/name).is_symlink()]
            if len(current.relative_to(top).parts)>3:dirs[:]=[];continue
            for name in ('screenshare','client'):
                if name in dirs:roots.append(current/name);dirs.remove(name)
    targets=[]
    for root in roots:
        if not root.is_dir():continue
        scope(root)
        for child in root.iterdir():
            if child.name in KEEP or child.name.startswith(('.env','.private','.secret')) or 'evidence' in child.name.lower() or child.suffix.lower() in SECRET_SUFFIX:continue
            if child.is_symlink():continue
            scope(child)
            if child.is_dir():
                files=[p for p in child.rglob('*') if p.is_file() and not p.is_symlink()]
                if any(p.suffix.lower() in SECRET_SUFFIX or p.name.startswith('.env') for p in files):continue
                if any(p.is_dir() and (p.name in KEEP or 'evidence' in p.name.lower()) for p in child.rglob('*')):continue
            else:files=[child]
            targets.append({'path':str(child),'bytes':sum(p.stat().st_size for p in files),'files':len(files),'inode':child.stat().st_ino,'device':child.stat().st_dev})
    ids=subprocess.check_output(['docker','ps','-q'],text=True).split()
    mounts=[]
    if ids:
        for container in json.loads(subprocess.check_output(['docker','inspect',*ids])):
            mounts.extend(m['Source'] for m in container['Mounts'])
    for target in targets:
        for mount in mounts:
            a=Path(target['path']);b=Path(mount)
            if a==b or a.is_relative_to(b) or b.is_relative_to(a):raise RuntimeError('Active container owns source target: '+str(a))
    return {'targets':targets,'bytes':sum(t['bytes'] for t in targets),'files':sum(t['files'] for t in targets),'running_mounts_checked':len(mounts)}

if sys.argv[1]=='preview':
    result=inventory();(TASK/'client-cleanup-preview.json').write_text(json.dumps(result,indent=2));print(json.dumps({k:v for k,v in result.items() if k!='targets'}))
elif sys.argv[1]=='archive':
    result=inventory();archive=TASK/'client-source-cleanup-backup.tar.gz'
    assert not archive.exists()
    with tarfile.open(archive,'w:gz') as output:
        for target in result['targets']:output.add(target['path'],arcname=target['path'].lstrip('/'),recursive=True)
    digest=hashlib.sha256(archive.read_bytes()).hexdigest()
    result.update(archive=str(archive),archive_sha256=digest)
    (TASK/'client-cleanup-preview.json').write_text(json.dumps(result,indent=2));print(json.dumps({'archive_bytes':archive.stat().st_size,'archive_sha256':digest,'targets':len(result['targets'])}))
elif sys.argv[1]=='remove':
    expected=sys.argv[2];saved=json.loads((TASK/'client-cleanup-preview.json').read_text());assert expected==saved['archive_sha256']
    assert hashlib.sha256(Path(saved['archive']).read_bytes()).hexdigest()==expected
    current=inventory();assert current['targets']==saved['targets'],'Source inventory changed since backup'
    for target in saved['targets']:
        path=Path(target['path']);scope(path);assert path.stat().st_ino==target['inode'] and path.stat().st_dev==target['device']
        if path.is_dir():shutil.rmtree(path)
        else:path.unlink()
    result={'removed_targets':len(saved['targets']),'removed_source_bytes':saved['bytes'],'backup_sha256':expected,'published_runtime_and_caches_retained':True}
    (TASK/'client-cleanup-result.json').write_text(json.dumps(result,indent=2));print(json.dumps(result))
else:raise SystemExit('Expected preview, archive or remove')
