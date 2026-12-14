from pathlib import Path
import datetime,hashlib,json,stat,sys,urllib.request
task=Path(__file__).resolve().parent
inventory=json.loads((task/'release-inventory.json').read_bytes())
config=json.loads((task/'readback-config.json').read_bytes())
paths={
 'native-update-manifest.json':'native-update-manifest.json',
 'releases/0.2.9/native-update-manifest.json':'native-update-manifest.json',
 'releases/0.2.9/OrbitChat-Rust-0.2.9-native-runtime-windows-x86_64.zip':'OrbitChat-Rust-0.2.9-native-runtime-windows-x86_64.zip',
 'releases/0.2.9/orbitchat-rust-0.2.9-1-x86_64.pkg.tar.zst':'orbitchat-rust-0.2.9-1-x86_64.pkg.tar.zst',
 'arch/0.2.9/flint-chat-0.2.9-2-x86_64.pkg.tar.zst':'flint-chat-0.2.9-2-x86_64.pkg.tar.zst',
 'downloads/0.2.9/index.html':'download-index.html',
 'downloads/0.2.9/SHA256SUMS.txt':'SHA256SUMS.txt',
 'downloads/0.2.9/SOURCE.json':'SOURCE.json',
 'android/mobile-update-manifest.json':'mobile-update-manifest.json',
 'android/releases/0.2.9/mobile-update-manifest.json':'mobile-update-manifest.json',
 'android/releases/0.2.9/Flint-0.2.9-arm64.apk':'Flint-0.2.9-arm64.apk',
 'android/releases/0.2.9/SOURCE.json':'SOURCE.json',
 'android/releases/0.2.9/SHA256SUMS.txt':'SHA256SUMS.txt',
}
mode=sys.argv[1]
assert mode in ('server','public')
feed=Path('/var/www/html/orbitchat-native')
def read(path):
    digest=hashlib.sha256();size=0
    if mode=='public':
        stream=urllib.request.urlopen(urllib.request.Request('https://ghostdrive.zapto.org/native/'+path,headers={'Cache-Control':'no-cache'}),timeout=90)
    else:
        file=feed/path;info=file.stat()
        assert file.resolve()==file and stat.S_ISREG(info.st_mode) and (info.st_uid,info.st_gid)==(0,0)
        stream=file.open('rb')
    with stream:
        while data:=stream.read(1024*1024):size+=len(data);digest.update(data)
    return {'bytes':size,'sha256':digest.hexdigest()}
rows=[]
for path,name in paths.items():
    actual=read(path);assert actual==inventory[name],path
    rows.append({'path':path,**actual})
for path,expected in config['previous'].items():
    # Public rollback metadata is checked; server readback also hashes old payloads.
    if mode=='public' and not path.endswith('.json'):continue
    assert read(path)==expected,path
if mode=='server':
    parent=Path('/var/www/html').stat()
    assert (parent.st_uid,parent.st_gid,stat.S_IMODE(parent.st_mode))==(1000,1001,0o755)
result={'result':'PASS','exit_code':0,'mode':mode,'version':'0.2.9','android_version_code':20209,
        'source_commit':config['source_commit'],'matched_files':len(rows),'files':rows,
        'previous_0.2.8_retained':True,'at':datetime.datetime.now(datetime.timezone.utc).isoformat()}
(task/(mode+'-readback.json')).write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({'result':'PASS','mode':mode,'version':'0.2.9','matched_files':len(rows),'previous_0.2.8_retained':True}))
