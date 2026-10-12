from pathlib import Path
import hashlib, json, subprocess, zipfile
task=Path(__file__).resolve().parent
root=Path('I:/orbi chat/.codex/worktrees/android-ui-audit')
release=root/'screenshare/artifacts/release-0.2.8'
apk=release/'Flint-0.2.8-arm64.apk'
def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
previous=json.loads((task/'android-previous-manifest.json').read_bytes())
assert (previous['version'],previous['version_code'])==('0.2.7',20207)
log=(task/'evidence/android-signing.log').read_text()
assert 'certificate SHA-256 digest: '+previous['apk_signer_sha256'] in log
assert "package: name='dev.flint' versionCode='20208' versionName='0.2.8'" in log
assert "native-code: 'arm64-v8a'" in log
assert not subprocess.check_output(['git','status','--porcelain','--','screenshare/android','screenshare/src/chat.rs'],cwd=root).strip()
commit=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
source={'source_commit':commit,'base_commit':'61c036f00eeb3ed86246cec2b2220488a11a398e','branch':'fix/android-ui-audit','version':'0.2.8','version_code':20208,'release_only_overrides':[]}
(release/'SOURCE.json').write_text(json.dumps(source,indent=2)+'\n')
library=root/'screenshare/android/platform/app/build/intermediates/stripped_native_libs/release/stripReleaseDebugSymbols/out/lib/arm64-v8a/libflint_android.so'
with zipfile.ZipFile(apk) as archive:
    actual=hashlib.sha256(archive.read('lib/arm64-v8a/libflint_android.so')).hexdigest()
    assert actual==digest(library)
metadata={'version':'0.2.8','version_code':20208,'url':'https://ghostdrive.zapto.org/native/android/releases/0.2.8/Flint-0.2.8-arm64.apk','bytes':apk.stat().st_size,'sha256':digest(apk),'schema':1,'package':'dev.flint','abi':'arm64-v8a','min_sdk':28,'apk_signer_sha256':previous['apk_signer_sha256']}
(release/'mobile-update-manifest.json').write_text(json.dumps(metadata,indent=2)+'\n')
files={}
for name in ['Flint-0.2.8-arm64.apk','mobile-update-manifest.json','SOURCE.json']:
    p=release/name;files[name]={'bytes':p.stat().st_size,'sha256':digest(p)}
(release/'SHA256SUMS.txt').write_text(''.join(v['sha256']+'  '+n+'\n' for n,v in files.items()))
p=release/'SHA256SUMS.txt';files[p.name]={'bytes':p.stat().st_size,'sha256':digest(p)}
config={'android_before_sha256':digest(task/'android-previous-manifest.json'),'native_before_sha256':digest(task/'native-previous-manifest.json'),'source_commit':commit,'files':files,'native_library_sha256':actual}
(task/'publication-config.json').write_text(json.dumps(config,indent=2)+'\n')
(task/'release-inventory.json').write_text(json.dumps(files,indent=2)+'\n')
print(json.dumps({'metadata':metadata,'source_commit':commit,'native_library_sha256':actual}))
