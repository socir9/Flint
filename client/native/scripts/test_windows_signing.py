"""Actual missing/invalid signing credential gates without a substitute PFX."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

NATIVE=Path(__file__).resolve().parents[1]

@unittest.skipUnless(os.name=='nt','Windows Authenticode credential-provider test')
class SigningFailureTests(unittest.TestCase):
    def run_case(self,credentials,profile="production"):
        with tempfile.TemporaryDirectory(prefix='orbitchat-signing-negative-') as directory:
            root=Path(directory)
            # Existing actual unsigned native helper bytes; never execute/sign them.
            helper=Path(os.environ.get('CARGO_TARGET_DIR',NATIVE/'target'))/'debug/orbitchat-update.exe'
            self.assertTrue(helper.is_file())
            for name in ('orbitchat.exe','orbitchat-update.exe'):shutil.copy2(helper,root/name)
            policy=root/'public.json';policy.write_text(json.dumps({'profile':profile,'windowsPublisher':{'name':'OrbitChat','thumbprints':['A'*40],'requireTimestamp':profile=='production'}}))
            env=os.environ.copy()
            for name in ('SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','SIGNING_CERTIFICATE_THUMBPRINT'):env.pop(name,None)
            env.update(credentials,DISABLE_TELEMETRY='1')
            result=subprocess.run(['pwsh','-NoProfile','-NonInteractive','-File',str(NATIVE/'scripts/windows-authenticode-sign.ps1'),'-InputDirectory',str(root),'-PublicTrust',str(policy),'-Output',str(root/'signed.json')],env=env,capture_output=True,text=True)
            self.assertNotEqual(result.returncode,0)
            self.assertFalse((root/'signed.json').exists())
            for value in credentials.values():self.assertNotIn(value,result.stdout+result.stderr)
            return result.stdout+result.stderr

    def test_missing_material_cannot_produce_signing_provenance(self):
        self.assertIn('Production signing credential material is unavailable',self.run_case({}))

    def test_private_mode_rejects_pfx_even_before_importing_material(self):
        text=self.run_case({'SIGNING_CERTIFICATE_PFX_BASE64':'Tk9ULUFDU1RVQUwtUFJJVkFURS1L RVk='.replace(' ',''),'SIGNING_CERTIFICATE_PASSWORD':'DO-NOT-ECHO-private-provider-probe'},profile='private-self-signed')
        self.assertIn('PFX provider is prohibited',text)

    def test_invalid_pfx_password_never_appears_in_error_output(self):
        self.assertIn('Production PFX/password is invalid',self.run_case({'SIGNING_CERTIFICATE_PFX_BASE64':'Tk9ULTAtUFJJVkFURS1DRVJUSUZJQ0FURS1GSVhUVVJF','SIGNING_CERTIFICATE_PASSWORD':'DO-NOT-ECHO-invalid-credential-probe'}))

if __name__=='__main__':unittest.main()
