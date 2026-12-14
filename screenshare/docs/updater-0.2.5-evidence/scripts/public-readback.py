from pathlib import Path
import base64
import hashlib
import json
import urllib.request

release = Path('screenshare/artifacts/release-0.2.5')
origin = 'https://ghostdrive.zapto.org/native/'
def fetch(url):
    response = urllib.request.urlopen(urllib.request.Request(url, headers={'Accept-Encoding':'identity'}), timeout=60)
    assert response.status == 200 and response.geturl() == url
    return response
native = fetch(origin+'native-update-manifest.json').read()
mobile = fetch(origin+'android/mobile-update-manifest.json').read()
assert native == (release/'native-update-manifest.json').read_bytes()
assert mobile == (release/'mobile-update-manifest.json').read_bytes()
manifest = json.loads(native)
android = json.loads(mobile)
assert manifest['payload']['releaseVersion'] == android['version'] == '0.2.5'
assert android['version_code'] == 20205
artifacts = list(manifest['payload']['artifacts'].values())
artifacts += [{'url':android['url'], 'size':android['bytes'], 'sha256':android['sha256']}]
arch = release/'flint-chat-0.2.5-1-x86_64.pkg.tar.zst'
artifacts += [{'url':origin+'arch/0.2.5/'+arch.name, 'size':arch.stat().st_size, 'sha256':hashlib.sha256(arch.read_bytes()).hexdigest()}]
verified = []
for item in artifacts:
    count = 0; sha256 = hashlib.sha256(); sha512 = hashlib.sha512()
    with fetch(item['url']) as response:
        for chunk in iter(lambda:response.read(1024*1024), b''):
            count += len(chunk); sha256.update(chunk); sha512.update(chunk)
            assert count <= item['size']
    assert count == item['size'] and sha256.hexdigest() == item['sha256']
    if 'sha512' in item:
        assert base64.b64encode(sha512.digest()).decode() == item['sha512']
    verified.append({'url':item['url'], 'bytes':count, 'sha256':sha256.hexdigest()})
previous_native = fetch(origin+'releases/0.2.4/native-update-manifest.json').read()
previous_mobile = fetch(origin+'android/releases/0.2.4/mobile-update-manifest.json').read()
assert json.loads(previous_native)['payload']['releaseVersion'] == '0.2.4'
assert previous_mobile == Path('screenshare/docs/updater-0.2.5-evidence/android-previous-manifest.json').read_bytes()
assert b'Flint 0.2.5' in fetch(origin+'downloads/0.2.5/').read()
print(json.dumps({'result':'PASS', 'version':'0.2.5', 'native_manifest_sha256':hashlib.sha256(native).hexdigest(),
                  'mobile_manifest_sha256':hashlib.sha256(mobile).hexdigest(), 'verified_artifacts':verified,
                  'rollback_native_sha256':hashlib.sha256(previous_native).hexdigest(), 'rollback_android_retained':True}))
