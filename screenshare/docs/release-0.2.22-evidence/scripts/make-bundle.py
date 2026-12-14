from pathlib import Path
import hashlib,json,shutil,subprocess,zipfile
ROOT=Path('I:/flint-gui-integration')
OUT=ROOT/'screenshare/artifacts/release-0.2.22'
VERSION='0.2.22';SOURCE='c26bc08028ab8e7f062aadc33dbb835871691181'
def sha(path):
    digest=hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda:stream.read(1024*1024),b''):digest.update(block)
    return digest.hexdigest()
native=json.loads((OUT/'native-update-manifest.json').read_bytes())
assert native['payload']['releaseVersion']==VERSION
for item in native['payload']['artifacts'].values():
    path=OUT/item['url'].rsplit('/',1)[-1];assert sha(path)==item['sha256'] and path.stat().st_size==item['size']
apk=OUT/f'Flint-{VERSION}-arm64.apk'
tool=Path('I:/ACLib/.tools/sdk/build-tools/35.0.0')
verified=subprocess.check_output(['C:/Program Files/Java/jdk-17/bin/java.exe','-jar',str(tool/'lib/apksigner.jar'),'verify','--print-certs',str(apk)],text=True)
signer='5ab606000aa886bd4f580c0fd7f6eff53ca456d60bd77fabbbc704d542c2646e';assert signer in verified
badging=subprocess.check_output([str(tool/'aapt.exe'),'dump','badging',str(apk)],text=True)
assert "name='dev.flint'" in badging and "versionCode='20222'" in badging and "versionName='0.2.22'" in badging and "sdkVersion:'28'" in badging and "native-code: 'arm64-v8a'" in badging
with zipfile.ZipFile(apk) as archive:assert 'lib/arm64-v8a/libflint_android.so' in archive.namelist()
mobile={'schema':1,'version':VERSION,'version_code':20222,'url':f'https://ghostdrive.zapto.org/native/android/releases/{VERSION}/{apk.name}','bytes':apk.stat().st_size,'sha256':sha(apk),'package':'dev.flint','abi':'arm64-v8a','min_sdk':28,'apk_signer_sha256':signer}
(OUT/'mobile-update-manifest.json').write_text(json.dumps(mobile,indent=2)+'\n')
setup=Path('I:/flint-installer-0.2.22/screenshare/artifacts/release-0.2.22/installer/OrbitChat-Setup-0.2.22-x86_64.exe')
files=[OUT/'native-update-manifest.json',OUT/'OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip',OUT/'orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst',OUT/'flint-chat-0.2.22-1-x86_64.pkg.tar.zst',OUT/'Flint-0.2.22-linux-x86_64.tar.gz',apk,OUT/'mobile-update-manifest.json',setup]
inventory={path.name:{'bytes':path.stat().st_size,'sha256':sha(path)} for path in files}
(OUT/'release-inventory.json').write_text(json.dumps({'version':VERSION,'source_commit':SOURCE,'files':inventory},indent=2)+'\n')
bundle=OUT/'publication-bundle';bundle.mkdir()
release=bundle/'releases'/VERSION;release.mkdir(parents=True)
for name in ['native-update-manifest.json','OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip','orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst']:shutil.copyfile(OUT/name,release/name)
shutil.copyfile(OUT/'native-update-manifest.json',bundle/'native-update-manifest.json')
extras=bundle/'extras';extras.mkdir()
for path in files:
    if path.name in ['native-update-manifest.json','OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip','orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst']:continue
    shutil.copyfile(path,extras/path.name)
(extras/'SOURCE.json').write_text(json.dumps({'source_commit':SOURCE,'version':VERSION},indent=2)+'\n')
(extras/'SHA256SUMS.txt').write_text(''.join(f"{sha(path)}  {path.name}\n" for path in files))
links=['<h1>Flint 0.2.22</h1>']
for path in files:
    prefix='../../releases/0.2.22/' if path.name in ['native-update-manifest.json','OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip','orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst'] else './'
    links.append(f'<p><a href="{prefix}{path.name}">{path.name}</a></p>')
(extras/'index.html').write_text('\n'.join(links)+'\n')
configuration={'native_sha256':sha(OUT/'native-update-manifest.json'),'expected_native':'aa209d8fcd8f5edd7d9ac5ec620fcf2550c0cf5f22eafa2be54f58398c4c4334','expected_mobile':None,'files':{path.name:{'bytes':path.stat().st_size,'sha256':sha(path)} for path in extras.iterdir()}}
(bundle/'extras-config.json').write_text(json.dumps(configuration,indent=2)+'\n')
print(json.dumps({'result':'PASS','version':VERSION,'apk_signer_matches_previous':True,'files':len(files),'inventory':str(OUT/'release-inventory.json')}))
