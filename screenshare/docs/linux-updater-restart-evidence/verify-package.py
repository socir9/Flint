from pathlib import Path
import hashlib,json,subprocess
root=Path('/source/screenshare/artifacts/updater-restart')
package=root/'package/flint-chat-0.2.9-3-x86_64.pkg.tar.zst'
old=Path('/old-package/flint-chat-0.2.9-2-x86_64.pkg.tar.zst')
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
assert sha(old)=='a81d41396eb224b93c2dc0e249cc6e673890b64f104728a1e6d30bdd0f00ede2'
def entry(p,name):return subprocess.check_output(['bsdtar','-xOf',str(p),name])
info=entry(package,'.PKGINFO').decode()
assert 'pkgname = flint-chat\n' in info and 'pkgver = 0.2.9-3\n' in info
assert 'arch = x86_64\n' in info
app=entry(package,'usr/bin/orbitchat-rust')
helper=entry(package,'usr/bin/orbitchat-update')
assert app==entry(package,'usr/bin/flint')==entry(old,'usr/bin/flint')
assert helper==entry(package,'usr/bin/flint-update')==(root/'runtime/orbitchat-update').read_bytes()
desktop=entry(package,'usr/share/applications/flint.desktop').decode()
assert 'Exec=/usr/bin/orbitchat-rust\n' in desktop
source={'package':'flint-chat','version':'0.2.9-3','application_source_commit':'0ffaec1d183b904dcc8ce57bf9a615d75a3d4419','helper_source_commit':'c6a41b293c8588bcc9908a1fdbde54c82d52816f','application_sha256':hashlib.sha256(app).hexdigest(),'helper_sha256':hashlib.sha256(helper).hexdigest(),'artifact':package.name,'bytes':package.stat().st_size,'sha256':sha(package),'result':'PASS'}
(root/'SOURCE.json').write_text(json.dumps(source,indent=2)+'\n')
print(json.dumps(source))
