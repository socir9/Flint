"""Real DPAPI/key-provider security regressions; no secret values are logged."""
import base64, hashlib, json, os, shutil, subprocess, tempfile, unittest
from pathlib import Path
NATIVE=Path(__file__).resolve().parents[1]
SCRIPT=NATIVE/'scripts/private-release-material.ps1'
@unittest.skipUnless(os.name=='nt','Windows CurrentUser DPAPI key provider')
class PrivateKeyTests(unittest.TestCase):
    def call(self, action, directory):
        return subprocess.run(['pwsh','-NoProfile','-NonInteractive','-File',str(SCRIPT),'-Action',action,'-Directory',str(directory)],capture_output=True,text=True)
    def test_real_key_is_dpapi_protected_and_provider_matches_public_key(self):
        with tempfile.TemporaryDirectory(prefix='orbi-private-key-test-') as temporary:
            root=Path(temporary)/'keys'
            created=self.call('initialize-key',root)
            self.assertEqual(created.returncode,0,'Key initialization failed; diagnostic suppressed')
            public=json.loads((root/'metadata-public.json').read_text(encoding='utf-8-sig'))
            private=self.call('emit-key',root)
            self.assertEqual(private.returncode,0,'Key provider failed; diagnostic suppressed')
            clear=private.stdout.strip()
            self.assertEqual(len(base64.b64decode(public['public_key_spki_base64'])),44)
            cipher=(root/'metadata-key.dpapi').read_bytes()
            self.assertFalse(clear.encode() in cipher,'Plaintext private key appeared in storage')
            self.assertFalse(any(p.suffix.lower() in {'.pfx','.p12','.pem','.pkcs8'} for p in root.iterdir()))
            script="const c=require('node:crypto');let b='';process.stdin.on('data',x=>b+=x);process.stdin.on('end',()=>{const k=c.createPrivateKey({key:Buffer.from(b.trim(),'base64'),format:'der',type:'pkcs8'});process.stdout.write(c.createPublicKey(k).export({format:'der',type:'spki'}).toString('base64'));});"
            proof=subprocess.run(['node','-e',script],input=clear,capture_output=True,text=True)
            self.assertEqual(proof.returncode,0,'Private key decode failed')
            self.assertEqual(proof.stdout,public['public_key_spki_base64'])
            isolated=Path(temporary)/'a/b/provider.ps1';isolated.parent.mkdir(parents=True);shutil.copy2(SCRIPT,isolated)
            isolated_result=subprocess.run(['pwsh','-NoProfile','-NonInteractive','-File',str(isolated),'-Action','emit-key','-Directory',str(root),'-RepositoryRoot',str(NATIVE.parent.parent)],capture_output=True,text=True)
            self.assertEqual(isolated_result.returncode,0,'Isolated reviewed provider failed')
            self.assertEqual(hashlib.sha256(isolated_result.stdout.strip().encode()).hexdigest(),hashlib.sha256(clear.encode()).hexdigest())
            prior=hashlib.sha256(cipher).hexdigest();again=self.call('initialize-key',root)
            self.assertNotEqual(again.returncode,0)
            self.assertEqual(hashlib.sha256((root/'metadata-key.dpapi').read_bytes()).hexdigest(),prior)
    def test_private_material_cannot_be_created_inside_repository(self):
        result=self.call('initialize-key',NATIVE/'artifacts/must-not-create-private-material')
        self.assertNotEqual(result.returncode,0)
        self.assertFalse((NATIVE/'artifacts/must-not-create-private-material').exists())
if __name__=='__main__':unittest.main()
