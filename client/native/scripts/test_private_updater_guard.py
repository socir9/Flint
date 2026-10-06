"""Configured private trust must match, and only the exact intentional guard may pass."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SCRIPT=Path(__file__).with_name('verify-private-updater-guard.py')
driver=None
if SCRIPT.is_file():
    spec=importlib.util.spec_from_file_location('private_updater_guard_test',SCRIPT)
    driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
MESSAGE='This migration verification requires disabled production trust; no real feed was contacted'


def fixture():
    public={'profile':'private-self-signed','source':'https://ghostdrive.zapto.org/native/',
            'keys':{'owned':'public'},'windowsPublisher':{'name':'OrbitChat Private Release',
                'thumbprints':['A'*40],'requireTimestamp':False}}
    digest=hashlib.sha256(json.dumps(public,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest()
    app={'name':'OrbitChat','version':'0.1.1','runtime':'Rust','javascript_runtime':False,
         'update_profile':'private-self-signed','update_trust_identity':digest,'update_trust_public':public}
    helper={**copy.deepcopy(app),'name':'OrbitChat native updater','source_configured':True}
    return public,app,helper,digest


class PrivateUpdaterGuardTests(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(driver,'The profile-specific negative updater verifier is required')

    def test_actual_identity_shape_with_app_source_in_embedded_policy_is_supported(self):
        public,app,helper,digest=fixture()
        identity=driver.validate_identities(app,helper,public)
        self.assertEqual(identity['update_trust_identity'],digest)
        self.assertEqual(identity['version'],'0.1.1')

    def test_wrong_profiles_sources_versions_identity_or_policy_are_rejected(self):
        for mutation in ['profile','source-disabled','digest','public','version','app-explicit-disabled','missing-feed']:
            public,app,helper,_=fixture()
            if mutation=='profile':app['update_profile']='development'
            if mutation=='source-disabled':helper['source_configured']=False
            if mutation=='digest':helper['update_trust_identity']='0'*64
            if mutation=='public':helper['update_trust_public']['windowsPublisher']['name']='Different publisher'
            if mutation=='version':helper['version']='0.1.0'
            if mutation=='app-explicit-disabled':app['source_configured']=False
            if mutation=='missing-feed':public['source']=None
            with self.subTest(mutation=mutation),self.assertRaises((RuntimeError,ValueError)):
                driver.validate_identities(app,helper,public)

    def test_only_exit_one_and_the_exact_guard_message_are_expected(self):
        expected=subprocess.CompletedProcess([],1,stdout='fixture gates finished',stderr=f'Error: "{MESSAGE}"\n')
        driver.validate_guard_result(expected)
        for code,message in [(0,f'Error: "{MESSAGE}"'),(101,f'Error: "{MESSAGE}"'),
                             (1,'Error: "different failure"'),(1,f'Error: "prefix {MESSAGE}"'),
                             (1,f'Error: "{MESSAGE}"\nError: "another failure"')]:
            with self.subTest(code=code,message=message),self.assertRaises(RuntimeError):
                driver.validate_guard_result(subprocess.CompletedProcess([],code,stdout='',stderr=message))

    def test_verifier_runs_both_identities_before_the_actual_negative_guard(self):
        public,app,helper,digest=fixture();commands=[]
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);binary=root/'orbitchat.exe';binary.write_bytes(b'owned application')
            (root/'orbitchat-update.exe').write_bytes(b'owned helper')
            policy=root/'public.json';policy.write_text(json.dumps(public))
            def child(command,**kwargs):
                commands.append(command)
                if command[1]=='--verify-updater':return subprocess.CompletedProcess(command,1,'',f'Error: "{MESSAGE}"\n')
                value=helper if Path(command[0]).name=='orbitchat-update.exe' else app
                return subprocess.CompletedProcess(command,0,json.dumps(value),'')
            with patch.object(driver.subprocess,'run',side_effect=child):
                result=driver.verify_private_guard(binary,policy)
        self.assertEqual([command[1] for command in commands],['--build-info','--build-info','--verify-updater'])
        self.assertEqual(result['guard_exit_code'],1)
        self.assertEqual(result['update_trust_identity'],digest)
        self.assertIs(result['positive_configured_update_executed'],False)

    def test_identity_child_failure_never_reaches_the_guard(self):
        public,_,_,_=fixture()
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);binary=root/'orbitchat.exe';binary.write_bytes(b'owned application')
            (root/'orbitchat-update.exe').write_bytes(b'owned helper')
            policy=root/'public.json';policy.write_text(json.dumps(public))
            with patch.object(driver.subprocess,'run',return_value=subprocess.CompletedProcess([],2,'','unrelated failure')) as child:
                with self.assertRaises(RuntimeError):driver.verify_private_guard(binary,policy)
            self.assertEqual(child.call_count,1)


if __name__=='__main__':unittest.main()
