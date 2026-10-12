from pathlib import Path
import json
import subprocess
import tarfile

root = Path('/home/scr/flint-build-0.2.5-273f5c9-20261011')
evidence = root/'source/screenshare/docs/updater-0.2.5-evidence'
receipt = {'base_digest':(root/'base-digest.txt').read_text().strip(),
           'image_id':subprocess.check_output(['docker','image','inspect','flint-release:0.2.5','--format','{{.Id}}'], text=True).strip(),
           'rust':'1.99.0','clang':'23.1.1','source_base':'273f5c9','arch':'x86_64','headless':True}
(evidence/'linux-builder-receipt.json').write_text(json.dumps(receipt, indent=2))
paths = ['/var/www/html','/var/www/html/orbitchat-native',
         '/var/www/html/orbitchat-native/releases/0.2.5',
         '/var/www/html/orbitchat-native/android/releases/0.2.5',
         '/var/www/html/orbitchat-native/native-update-manifest.json',
         '/var/www/html/orbitchat-native/android/mobile-update-manifest.json']
state = [{'path':p, 'uid':Path(p).stat().st_uid, 'gid':Path(p).stat().st_gid,
          'mode':oct(Path(p).stat().st_mode & 0o777)} for p in paths]
assert (state[0]['uid'],state[0]['gid'],state[0]['mode']) == (1000,1001,'0o755')
assert all(x['uid'] == x['gid'] == 0 for x in state[1:])
(evidence/'server-ownership.json').write_text(json.dumps({'result':'PASS','paths':state}, indent=2))
files = sorted(p for p in evidence.iterdir() if p.name.startswith(('linux-','native-','extras-','server-')) and p.suffix in ('.json','.log'))
with tarfile.open(root/'linux-evidence.tar.gz', 'w:gz') as archive:
    for path in files:
        archive.add(path, arcname=path.name)
print(json.dumps({'evidence_files':len(files),'bytes':(root/'linux-evidence.tar.gz').stat().st_size}))
