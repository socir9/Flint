from pathlib import Path
import concurrent.futures,hashlib,json,urllib.request
ROOT=Path('I:/flint-gui-integration');OUT=ROOT/'screenshare/artifacts/release-0.2.22';BASE='https://ghostdrive.zapto.org/native/'
inventory=json.loads((OUT/'release-inventory.json').read_bytes())['files']
names={
 'native-update-manifest.json':'native-update-manifest.json',
 'releases/0.2.22/native-update-manifest.json':'native-update-manifest.json',
 'releases/0.2.22/OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip':'OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip',
 'releases/0.2.22/orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst':'orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst',
 'arch/0.2.22/flint-chat-0.2.22-1-x86_64.pkg.tar.zst':'flint-chat-0.2.22-1-x86_64.pkg.tar.zst',
 'downloads/0.2.22/Flint-0.2.22-linux-x86_64.tar.gz':'Flint-0.2.22-linux-x86_64.tar.gz',
 'installers/0.2.22/Flint-Setup-0.2.22-x86_64.exe':'OrbitChat-Setup-0.2.22-x86_64.exe',
 'android/mobile-update-manifest.json':'mobile-update-manifest.json',
 'android/releases/0.2.22/mobile-update-manifest.json':'mobile-update-manifest.json',
 'android/releases/0.2.22/Flint-0.2.22-arm64.apk':'Flint-0.2.22-arm64.apk'}
def verify(pair):
    path,name=pair;expected=inventory[name];digest=hashlib.sha256();size=0
    with urllib.request.urlopen(urllib.request.Request(BASE+path,headers={'Accept-Encoding':'identity'}),timeout=60) as response:
        assert response.status==200 and response.url==BASE+path
        for block in iter(lambda:response.read(1024*1024),b''):size+=len(block);digest.update(block)
    assert size==expected['bytes'] and digest.hexdigest()==expected['sha256'],path
    return {'path':path,'bytes':size,'sha256':digest.hexdigest()}
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as workers:results=list(workers.map(verify,names.items()))
with urllib.request.urlopen(BASE+'downloads/0.2.22/',timeout=30) as response:page=response.read().decode();assert response.status==200 and 'Flint-Setup-0.2.22-x86_64.exe' in page
result={'result':'PASS','source':'public HTTPS readback','version':'0.2.22','matched_files':len(results),'files':results}
(ROOT/'screenshare/docs/release-0.2.22-evidence/public-readback-report.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({'result':'PASS','matched_files':len(results),'version':'0.2.22'}))
