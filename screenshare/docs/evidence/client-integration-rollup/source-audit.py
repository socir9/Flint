from pathlib import Path
import subprocess,json
root=Path('I:/orbi chat/.codex/worktrees/client-integration-rollup')
def git(*args):return subprocess.check_output(['git',*args],cwd=root).decode().strip()
heads=['fix/attachment-previews','fix/legacy-media-preview','fix/android-ui-audit','release/flint-updater-0.2.5']
for head in heads:subprocess.run(['git','merge-base','--is-ancestor',head,'HEAD'],cwd=root,check=True)
desktop=['screenshare/src','screenshare/ui','screenshare/Cargo.toml','screenshare/Cargo.lock','screenshare/packaging/PKGBUILD','screenshare/packaging/PKGBUILD.updater-bridge','screenshare/scripts/package-arch.py']
assert not git('diff','fix/legacy-media-preview','--',*desktop)
android=['screenshare/android/src','screenshare/android/ui/call.slint','screenshare/android/ui/profile.slint','screenshare/android/preview','screenshare/android/Cargo.toml','screenshare/android/Cargo.lock','screenshare/android/platform/app/build.gradle']
assert not git('diff','fix/android-ui-audit','--',*android)
assert not git('diff','--name-only','--diff-filter=U')
changed=git('diff','--name-only','origin/integration','HEAD').splitlines()
assert all(p.startswith('screenshare/') or p=='docs/coordination/client.md' for p in changed)
assert 'versionCode 20208' in (root/'screenshare/android/platform/app/build.gradle').read_text()
result={'result':'PASS','source_head':git('rev-parse','HEAD'),'included_heads':{h:git('rev-parse',h) for h in heads},'desktop_unchanged_from_published_0.2.8':True,'android_platform_fixes_retained':True,'shared_chat':'desktop indexed implementation includes Android primary-preview behavior','changed_paths':len(changed),'unresolved_conflicts':False,'backend_contract_changes':False}
Path(__file__).with_name('source-audit.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result))
