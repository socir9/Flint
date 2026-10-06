"""Actual private signing for one explicitly scoped bootstrap executable."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import tempfile
import unittest

NATIVE=Path(__file__).resolve().parents[1]
class InstallerSigning(unittest.TestCase):
    def test_actual_single_setup_signing_and_extra_file_rejection(self):
        if os.name!='nt':self.skipTest('Actual Windows Authenticode required')
        tools=sorted((Path(os.environ['ProgramFiles(x86)'])/'Windows Kits/10/bin').glob('*/x64/signtool.exe'))
        self.assertTrue(tools)
        tool=tools[-1]
        with tempfile.TemporaryDirectory(prefix='orbitchat-installer-sign-test-') as temporary:
            root=Path(temporary);source=root/'input';source.mkdir()
            executable=source/'OrbitChat-Setup-0.1.0-x86_64.exe'
            shutil.copy2(tool,executable)
            subprocess.run([str(tool),'remove','/s',str(executable)],capture_output=True,check=True)
            policy=root/'public.json';shutil.copy2(NATIVE/'private-release/public-trust-local.json',policy)
            env={k:v for k,v in os.environ.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']}
            env['SIGNING_CERTIFICATE_THUMBPRINT']='2A249F8D5F61A1D1044DFEFF062749295B651F16'
            command=['pwsh','-NoProfile','-NonInteractive','-File',str(NATIVE/'scripts/windows-authenticode-sign.ps1'),'-InputDirectory',str(source),'-PublicTrust',str(policy),'-Output',str(root/'signature.json'),'-SigningPurpose','installer','-InstallerRole','setup','-InstallerVersion','0.1.0']
            result=subprocess.run(command,env=env,capture_output=True,text=True)
            self.assertEqual(result.returncode,0,result.stderr)
            receipt=json.loads((root/'signature.json').read_text(encoding='utf-8-sig'))
            self.assertEqual(list(receipt['executables']),[executable.name])
            self.assertEqual(receipt['executables'][executable.name]['status'],'Valid')
            (source/'unexpected.exe').write_bytes(b'not an owned installer')
            command[command.index('-Output')+1]=str(root/'must-not-sign.json')
            result=subprocess.run(command,env=env,capture_output=True,text=True)
            self.assertNotEqual(result.returncode,0)
            self.assertFalse((root/'must-not-sign.json').exists())

if __name__=='__main__':unittest.main()
