"""An unreviewed checkout must not reach the DPAPI provider."""
import json, os, shutil, subprocess, tempfile, unittest
from pathlib import Path
NATIVE=Path(__file__).resolve().parents[1]
@unittest.skipUnless(os.name=='nt','Local Windows release orchestrator')
class SourceGuardTests(unittest.TestCase):
 def test_release_branch_is_private_only_and_still_requires_build_inputs(self):
  with tempfile.TemporaryDirectory(prefix='orbi-release-ref-test-') as temporary:
   repo=Path(temporary)/'repo';scripts=repo/'client/native/scripts';scripts.mkdir(parents=True)
   shutil.copy2(NATIVE/'scripts/release-native.py',scripts/'release-native.py')
   subprocess.run(['git','init','-q','-b','release/0.1.1-live'],cwd=repo,check=True)
   subprocess.run(['git','add','.'],cwd=repo,check=True)
   subprocess.run(['git','-c','user.name=Source Guard Test','-c','user.email=source-guard@invalid','commit','-q','-m','test checkpoint'],cwd=repo,check=True)
   env={k:v for k,v in os.environ.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']}
   env.update(SIGNING_CERTIFICATE_THUMBPRINT='A'*40,CARGO_TARGET_DIR=str(Path(temporary)/'missing-build'))
   public=Path(temporary)/'public.json'
   command=['python',str(scripts/'release-native.py'),'--unsigned-windows',str(Path(temporary)/'unsigned.zip'),'--arch',str(Path(temporary)/'arch.pkg.tar.zst'),'--public-trust',str(public),'--key-id','private','--version','0.1.1','--minimum','0.1.0','--source-ref','refs/heads/release/0.1.1-live','--output',str(repo/'client/native/artifacts/release'),'--feed-dir',str(Path(temporary)/'feed'),'--private-key-provider',str(Path(temporary)/'protected-key')]
   for profile, expected in [('private-self-signed','Build the release authority'),('production','approved release ref')]:
    public.write_text(json.dumps({'profile':profile}))
    attempt=command if profile=='private-self-signed' else command[:-2]
    environment=env if profile=='private-self-signed' else dict(env,ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64='invalid-test-placeholder-never-used')
    result=subprocess.run(attempt,env=environment,capture_output=True,text=True)
    self.assertNotEqual(result.returncode,0)
    self.assertIn(expected,result.stdout)
    self.assertFalse((repo/'client/native/artifacts/release').exists())
 def test_dirty_source_never_executes_private_key_provider(self):
  with tempfile.TemporaryDirectory(prefix='orbi-private-source-test-') as temporary:
   repo=Path(temporary)/'repo';scripts=repo/'client/native/scripts';scripts.mkdir(parents=True)
   shutil.copy2(NATIVE/'scripts/release-native.py',scripts/'release-native.py')
   marker=Path(temporary)/'provider-ran.txt'
   (scripts/'private-release-material.ps1').write_text("[IO.File]::WriteAllText($env:ORBITCHAT_PROVIDER_TEST_MARKER,'unreviewed provider executed')")
   subprocess.run(['git','init','-q','-b','feat/private-self-signed-release'],cwd=repo,check=True)
   subprocess.run(['git','add','.'],cwd=repo,check=True)
   subprocess.run(['git','-c','user.name=Source Guard Test','-c','user.email=source-guard@invalid','commit','-q','-m','test checkpoint'],cwd=repo,check=True)
   (repo/'dirty.txt').write_text('unreviewed change')
   public=Path(temporary)/'public.json';public.write_text(json.dumps({'profile':'private-self-signed'}))
   env={k:v for k,v in os.environ.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']}
   env.update(SIGNING_CERTIFICATE_THUMBPRINT='A'*40,ORBITCHAT_PROVIDER_TEST_MARKER=str(marker))
   command=['python',str(scripts/'release-native.py'),'--unsigned-windows',str(Path(temporary)/'unsigned.zip'),'--arch',str(Path(temporary)/'arch.pkg.tar.zst'),'--public-trust',str(public),'--key-id','private','--version','0.1.1','--minimum','0.1.0','--source-ref','refs/heads/feat/private-self-signed-release','--output',str(repo/'client/native/artifacts/release'),'--feed-dir',str(Path(temporary)/'feed'),'--private-key-provider',str(Path(temporary)/'protected-key')]
   result=subprocess.run(command,env=env,capture_output=True,text=True)
   self.assertNotEqual(result.returncode,0)
   self.assertIn('source must be clean and committed',result.stdout)
   self.assertFalse(marker.exists(),'Unreviewed provider ran before source rejection')
   self.assertFalse((repo/'client/native/artifacts/release').exists())
if __name__=='__main__':unittest.main()
