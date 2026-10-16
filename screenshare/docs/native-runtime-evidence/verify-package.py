import hashlib,json,pathlib,subprocess
root=pathlib.Path('/home/blender/Downloads/screenshare')
package=root/'integration-work/fix-native-runtime/package/flint-chat-0.2.25-17-x86_64.pkg.tar.zst'
target=root/'integration-work/OrbitChat-integration/screenshare/target/release'
info=subprocess.check_output(['bsdtar','-xOf',str(package),'.PKGINFO'],text=True)
assert 'pkgver = 0.2.25-17\n' in info
assert 'depend = qt6-base\n' in info and 'depend = qt6-wayland\n' in info
assert 'gnome-keyring' not in info
for installed,built in [('flint','screenshare'),('flint-update','orbitchat-update')]:
 data=subprocess.check_output(['bsdtar','-xOf',str(package),'usr/bin/'+installed])
 assert hashlib.sha256(data).digest()==hashlib.sha256((target/built).read_bytes()).digest()
ldd=subprocess.check_output(['ldd',str(target/'screenshare')],text=True)
assert 'libQt6Widgets.so.6' in ldd and 'not found' not in ldd
print(json.dumps({'result':'PASS','package':package.name,'binary_matches':True,'qt_runtime_linked':True,'sha256':hashlib.sha256(package.read_bytes()).hexdigest()}))
