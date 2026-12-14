from pathlib import Path
import hashlib
import json
import re
import urllib.request
import zipfile

root = Path.cwd()
release = root / 'screenshare/artifacts/release-0.2.5'
apk = release / 'Flint-0.2.5-arm64.apk'
evidence = root / 'screenshare/docs/updater-0.2.5-evidence'
old_bytes = urllib.request.urlopen('https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json', timeout=20).read()
previous = json.loads(old_bytes)
signing = (evidence / 'android-signing.log').read_text(encoding='utf-8')
assert 'certificate SHA-256 digest: ' + previous['apk_signer_sha256'] in signing
assert "package: name='dev.flint' versionCode='20205' versionName='0.2.5'" in signing
assert "native-code: 'arm64-v8a'" in signing
library = root / 'screenshare/android/platform/app/build/intermediates/stripped_native_libs/release/stripReleaseDebugSymbols/out/lib/arm64-v8a/libflint_android.so'
with zipfile.ZipFile(apk) as archive:
    native = archive.read('lib/arm64-v8a/libflint_android.so')
    assert len(native) > 10*1024*1024 and native == library.read_bytes()
metadata = {'version':'0.2.5', 'version_code':20205,
            'url':'https://ghostdrive.zapto.org/native/android/releases/0.2.5/Flint-0.2.5-arm64.apk',
            'bytes':apk.stat().st_size, 'sha256':hashlib.sha256(apk.read_bytes()).hexdigest(),
            'schema':1, 'package':'dev.flint', 'abi':'arm64-v8a', 'min_sdk':28,
            'apk_signer_sha256':previous['apk_signer_sha256']}
(release / 'mobile-update-manifest.json').write_text(json.dumps(metadata, indent=2)+'\n', encoding='utf-8')
(evidence / 'android-previous-manifest.json').write_bytes(old_bytes)
print(json.dumps({'result':'PASS', 'metadata':metadata,
                  'native_library_sha256':hashlib.sha256(native).hexdigest(),
                  'previous_manifest_sha256':hashlib.sha256(old_bytes).hexdigest()}))
