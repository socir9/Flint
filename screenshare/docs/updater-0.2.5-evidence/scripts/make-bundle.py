from pathlib import Path
import hashlib
import json
import urllib.request

release = Path('screenshare/artifacts/release-0.2.5')
evidence = Path('screenshare/docs/updater-0.2.5-evidence')
old = urllib.request.urlopen('https://ghostdrive.zapto.org/native/native-update-manifest.json', timeout=30).read()
assert hashlib.sha256(old).hexdigest() == '978f62e7a7837b5db77a507345c21e9ff7bf5b93a1adb4ec04563cd68026b379'
(evidence/'native-previous-manifest.json').write_bytes(old)
html = '''<!doctype html><html lang="pl"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Flint 0.2.5</title><style>body{font:18px system-ui;max-width:760px;margin:4rem auto;padding:0 1.5rem;line-height:1.6}a{color:#5141ba}</style><h1>Flint 0.2.5</h1><p>Aktualizację zainstalowanej aplikacji uruchom w Flint, w zakładce Updates.</p><ul><li><a href="/native/releases/0.2.5/OrbitChat-Rust-0.2.5-native-runtime-windows-x86_64.zip">Windows x64 — ZIP klienta</a></li><li><a href="/native/arch/0.2.5/flint-chat-0.2.5-1-x86_64.pkg.tar.zst">Arch Linux x64 — flint-chat</a></li><li><a href="/native/android/releases/0.2.5/Flint-0.2.5-arm64.apk">Android ARM64 — APK</a></li></ul><p>Android poprosi o potwierdzenie instalacji. Linux: pakiet dla Arch i systemów zgodnych z pacman.</p><p><a href="SHA256SUMS.txt">Sumy SHA-256</a></p></html>'''
(release/'download-index.html').write_text(html, encoding='utf-8')
artifact_names = ['OrbitChat-Rust-0.2.5-native-runtime-windows-x86_64.zip',
                  'orbitchat-rust-0.2.5-1-x86_64.pkg.tar.zst',
                  'flint-chat-0.2.5-1-x86_64.pkg.tar.zst', 'Flint-0.2.5-arm64.apk',
                  'native-update-manifest.json', 'mobile-update-manifest.json']
inventory = {}
for name in artifact_names:
    path = release/name
    inventory[name] = {'bytes':path.stat().st_size, 'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
(release/'SHA256SUMS.txt').write_text(''.join(v['sha256']+'  '+k+'\n' for k,v in inventory.items()), encoding='utf-8')
extras = ['Flint-0.2.5-arm64.apk','mobile-update-manifest.json','flint-chat-0.2.5-1-x86_64.pkg.tar.zst','download-index.html','SHA256SUMS.txt']
extra_inventory = {name:{'bytes':(release/name).stat().st_size, 'sha256':hashlib.sha256((release/name).read_bytes()).hexdigest()} for name in extras}
configuration = {'native_sha256':inventory['native-update-manifest.json']['sha256'],
                 'android_before_sha256':'9dca9d2d460f09ca11964e9863b099977569367f4caf8e043cea8ea120d0b082',
                 'files':extra_inventory}
Path('.codex/updater-server-task/extras-config.json').write_text(json.dumps(configuration, indent=2), encoding='utf-8')
(evidence/'release-inventory.json').write_text(json.dumps(inventory, indent=2), encoding='utf-8')
print(json.dumps({'result':'PASS','inventory':inventory}))
