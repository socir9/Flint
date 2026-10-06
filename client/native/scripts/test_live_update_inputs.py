"""Version selection and qualified pair provenance fail closed before installation."""
import copy
import base64
import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parent


def load(name, filename):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


driver = load("live_input_update_driver", "actual-update-e2e.py")
installer = load("live_input_installer", "verify-windows-installer.py")
live = load("live_input_acceptance", "verify-live-installed-update.py")
fixtures = load("live_input_archive_fixtures", "test_windows_installer.py")
CURRENT_HEAD='1'*40


def pair_fixture(scratch):
    historical=scratch/'historical';historical.mkdir()
    candidate=scratch/'candidate';candidate.mkdir()
    pair=scratch/'pair';pair.mkdir()
    policy=fixtures.trust();policy['source']=live.LIVE_SOURCE
    with patch.object(fixtures,'trust',return_value=policy):
        old,policy=fixtures.archive(historical,version='0.1.0')
        current,_=fixtures.archive(candidate,version='0.1.1')
    old=old.rename(historical/'OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip')
    setup=historical/'OrbitChat-Setup-0.1.0-x86_64.exe';setup.write_bytes(b'MZowned setup')
    uninstaller=historical/'OrbitChat-Uninstall-0.1.0-x86_64.exe';uninstaller.write_bytes(b'MZowned uninstaller')
    source=historical/'installer-source-receipt.json'
    source.write_text(json.dumps({'kind':'installer-source','source_sha':driver.HISTORICAL_SOURCE_SHA,
                                  'clean':True,'preparation_only':False}))
    files,_,identity=driver.inspect_windows_package(old,policy)
    payload=historical/'installer-payload-receipt.json'
    payload.write_text(json.dumps({'version':'0.1.0','profile':'private-self-signed','preparation_only':False,
        'compiler_smoke_only':False,'installer_source_receipt_sha256':driver.sha(source),'payload_archive_sha256':driver.sha(old),
        'native_marker_sha256':hashlib.sha256(files['native-install.json']).hexdigest(),'native_build_identity':identity,
        'setup':{'sha256':driver.sha(setup)},'uninstaller':{'sha256':driver.sha(uninstaller)}}))
    pins={path.name:driver.sha(path) for path in [source,payload,old,setup,uninstaller]}
    produced={'version':'0.1.1','artifact':current.name,'sha256':driver.sha(current),'bytes':current.stat().st_size}
    current_origin={'source_head':CURRENT_HEAD,'source_state':'clean','platform':'windows','public_trust':policy,
                    'prepared_only':True,'packages':[produced]}
    current_report=candidate/'manifest.json';current_report.write_text(json.dumps(current_origin))
    origin={'kind':'qualified-update-pair','schema':1,'source_head':CURRENT_HEAD,'source_state':'clean','prepared_only':True,
            'platform':'windows','public_trust':policy,'packages':[
                {'version':'0.1.0','artifact':str(old),'sha256':driver.sha(old),'bytes':old.stat().st_size,
                 'producer':{'kind':'qualified-historical-installer','source_head':driver.HISTORICAL_SOURCE_SHA,'root':str(historical)}},
                {**produced,'artifact':str(current),'producer':{'kind':'prepared-series','source_head':CURRENT_HEAD,
                  'manifest':str(current_report),'sha256':driver.sha(current_report)}}]}
    return historical,pins,pair,origin,current_report,current_origin


class VersionInputTests(unittest.TestCase):
    def test_explicit_same_version_install_reinstall_uses_both_expected_versions(self):
        arguments = ["--setup", "final.exe", "--next-setup", "final.exe", "--public-trust", "public.json",
                     "--authority-tool", "authority.exe", "--output", "evidence", "--base-version", "0.1.1",
                     "--next-version", "0.1.1"]
        try:
            options = installer.argument_parser().parse_args(arguments)
        except SystemExit:
            self.fail("Installer verifier must accept explicit base/next versions")
        self.assertEqual((options.base_version, options.next_version), ("0.1.1", "0.1.1"))

    def test_historical_installer_command_defaults_remain_compatible(self):
        options = installer.argument_parser().parse_args(["--setup", "old.exe", "--public-trust", "public.json",
                                                         "--authority-tool", "authority.exe", "--output", "evidence"])
        self.assertEqual((getattr(options, "base_version", None), getattr(options, "next_version", None)),
                         ("0.1.0", "0.1.1"))

    def test_current_only_preparation_never_creates_a_historical_or_future_version(self):
        self.assertTrue(hasattr(driver, "preparation_versions"), "Current-only preparation is required")
        self.assertEqual(driver.preparation_versions("0.1.1", True), ["0.1.1"])
        self.assertEqual(driver.preparation_versions("0.1.0", False), ["0.1.0", "0.1.1"])
        with self.assertRaises(RuntimeError):
            driver.preparation_versions("0.1.1", False)


class QualifiedProvenanceTests(unittest.TestCase):
    def test_historical_original_sha_is_retained_with_independent_current_candidate(self):
        artifacts=SCRIPTS.parent/'artifacts';artifacts.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=artifacts) as temporary:
            historical,pins,pair,origin,_,_=pair_fixture(Path(temporary))
            (pair/'manifest.json').write_text(json.dumps(origin))
            with patch.object(driver,'HISTORICAL_BASELINE',historical),patch.object(driver,'HISTORICAL_PINS',pins):
                result,packages=driver.load_prebuilt_packages(pair,CURRENT_HEAD,origin['public_trust'],True,'windows')
            self.assertEqual(result['validated_historical_producer']['source_head'],driver.HISTORICAL_SOURCE_SHA)
            self.assertEqual([entry['producer']['source_head'] for entry,_ in packages],
                             [driver.HISTORICAL_SOURCE_SHA,CURRENT_HEAD])

    def test_unqualified_prebuilt_never_accepts_a_historical_source_head(self):
        artifacts=SCRIPTS.parent/'artifacts';artifacts.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=artifacts) as temporary:
            _,_,pair,origin,_,_=pair_fixture(Path(temporary))
            origin.pop('kind');origin['source_head']=driver.HISTORICAL_SOURCE_SHA
            (pair/'manifest.json').write_text(json.dumps(origin))
            with self.assertRaises(RuntimeError):
                driver.load_prebuilt_packages(pair,CURRENT_HEAD,origin['public_trust'],False,'windows')

    def test_changed_receipts_packages_policy_or_candidate_head_are_rejected(self):
        for mutation in ['dirty-pair','old-relabel','old-root','receipt-bytes','policy','candidate-head',
                         'producer-hash','dirty-producer','unsigned-producer','candidate-bytes']:
            with self.subTest(mutation=mutation),tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
                historical,pins,pair,origin,current_report,current_origin=pair_fixture(Path(temporary))
                if mutation=='dirty-pair':origin['source_state']='dirty'
                if mutation=='old-relabel':origin['packages'][0]['producer']['source_head']=CURRENT_HEAD
                if mutation=='old-root':origin['packages'][0]['producer']['root']=str(pair)
                if mutation=='receipt-bytes':(historical/'installer-source-receipt.json').write_text('{}')
                if mutation=='policy':origin['public_trust']['source']='https://wrong.example/native/'
                if mutation=='candidate-head':origin['packages'][1]['producer']['source_head']='2'*40
                if mutation=='producer-hash':origin['packages'][1]['producer']['sha256']='0'*64
                if mutation in ['dirty-producer','unsigned-producer']:
                    if mutation=='dirty-producer':current_origin['source_state']='dirty'
                    else:current_origin['unsigned_only']=True
                    current_report.write_text(json.dumps(current_origin))
                    origin['packages'][1]['producer']['sha256']=driver.sha(current_report)
                if mutation=='candidate-bytes':Path(origin['packages'][1]['artifact']).write_bytes(b'changed')
                (pair/'manifest.json').write_text(json.dumps(origin))
                with patch.object(driver,'HISTORICAL_BASELINE',historical),patch.object(driver,'HISTORICAL_PINS',pins):
                    with self.assertRaises((RuntimeError,ValueError)):
                        driver.load_prebuilt_packages(pair,CURRENT_HEAD,origin['public_trust'],True,'windows')

    def test_arch_companion_retains_pinned_historical_report_and_current_source(self):
        with tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
            root=Path(temporary);pair=root/'pair';pair.mkdir();producer=root/'current';producer.mkdir()
            old=pair/'orbitchat-rust-0.1.0-2-x86_64.pkg.tar.zst';old.write_bytes(b'owned historical Arch')
            current=producer/'orbitchat-rust-0.1.1-1-x86_64.pkg.tar.zst';current.write_bytes(b'owned current Arch')
            policy=fixtures.trust();policy['source']=live.LIVE_SOURCE
            historical={'source_head':driver.HISTORICAL_SOURCE_SHA,'source_state':'clean','platform':'arch','prepared_only':True,
                        'public_trust':policy,'packages':[{'version':'0.1.0','artifact':old.name,'sha256':driver.sha(old),'bytes':old.stat().st_size}]}
            historical_report=pair/'original-arch-report.json';historical_report.write_text(json.dumps(historical))
            entry={'version':'0.1.1','artifact':current.name,'sha256':driver.sha(current),'bytes':current.stat().st_size}
            current_report=producer/'manifest.json';current_report.write_text(json.dumps({'source_head':CURRENT_HEAD,'source_state':'clean',
                'platform':'arch','prepared_only':True,'public_trust':policy,'packages':[entry]}))
            origin={'kind':'qualified-update-pair','schema':1,'source_head':CURRENT_HEAD,'source_state':'clean','platform':'arch',
                'prepared_only':True,'public_trust':policy,'packages':[
                    {**historical['packages'][0],'producer':{'kind':'qualified-historical-preparation','source_head':driver.HISTORICAL_SOURCE_SHA,
                        'root':str(driver.HISTORICAL_ARCH_BASELINE),'manifest':historical_report.name,'sha256':driver.sha(historical_report)}},
                    {**entry,'artifact':str(current),'producer':{'kind':'prepared-series','source_head':CURRENT_HEAD,
                        'manifest':str(current_report),'sha256':driver.sha(current_report)}}]}
            (pair/'manifest.json').write_text(json.dumps(origin))
            with patch.object(driver,'HISTORICAL_ARCH_REPORT_SHA',driver.sha(historical_report)),patch.object(driver,'HISTORICAL_ARCH_PACKAGE_SHA',driver.sha(old)):
                result,_=driver.load_prebuilt_packages(pair,CURRENT_HEAD,policy,True,'arch')
                self.assertEqual(result['validated_historical_producer']['source_head'],driver.HISTORICAL_SOURCE_SHA)
                origin['packages'][0]['producer']['source_head']=CURRENT_HEAD
                (pair/'manifest.json').write_text(json.dumps(origin))
                with self.assertRaises(RuntimeError):driver.load_prebuilt_packages(pair,CURRENT_HEAD,policy,True,'arch')


class LiveInputTests(unittest.TestCase):
    def test_live_config_and_cli_have_no_isolated_transport_or_key_input(self):
        config=live.live_configuration(Path('/owned'),Path('/owned/evidence'))
        self.assertIs(config['isolated_installer_feed'],False)
        self.assertIs(config['expect_failure'],False)
        arguments=['--series','live','--prebuilt-series','pair','--private-policy','public.json',
                   '--authority-tool','authority.exe','--installed-setup','old.exe']
        options=live.argument_parser().parse_args(arguments)
        self.assertEqual(options.prebuilt_series,'pair')
        for flag in ['--installer-feed-isolation','--private-key-stdin','--source','--ssl-cert-file']:
            with self.subTest(flag=flag),contextlib.redirect_stderr(io.StringIO()),self.assertRaises(SystemExit):
                live.argument_parser().parse_args(arguments+[flag])

    def test_runtime_environment_removes_credentials_and_network_overrides(self):
        hostile={'SystemRoot':'C:/Windows','HTTPS_PROXY':'http://127.0.0.1:443','SSL_CERT_FILE':'fixture-ca.pem',
                 'ORBITCHAT_UPDATE_TRUST_FILE':'fixture.json','ORBITCHAT_PRIVATE_KEY_PROVIDER':'protected',
                 'SIGNING_CERTIFICATE_PASSWORD':'test-only-secret','GST_PLUGIN_SYSTEM_PATH_1_0':'host-sdk'}
        with patch.dict(os.environ,hostile):
            environment=live.runtime_environment(Path('C:/owned/runtime'),Path('C:/owned/profile'))
        self.assertFalse(set(hostile)-{'SystemRoot'} & set(environment))
        self.assertEqual(environment['DISABLE_TELEMETRY'],'1')
        self.assertEqual(environment['GST_REGISTRY'],str(Path('C:/owned/profile/gst-registry.bin')))

    def test_live_feed_must_identify_exact_current_bytes_on_pinned_host(self):
        package=b'abc'
        envelope={'payload':{'schemaVersion':2,'releaseVersion':'0.1.1','artifacts':{'windows-zip':{
            'url':'https://ghostdrive.zapto.org/native/releases/0.1.1/windows/owned.zip','size':3,
            'sha256':'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
            'sha512':base64.b64encode(hashlib.sha512(package).digest()).decode()}}}}
        live.validate_live_manifest(envelope,package)
        for mutation in ['version','host','loopback','hash','size','sha512']:
            broken=copy.deepcopy(envelope);artifact=broken['payload']['artifacts']['windows-zip']
            if mutation=='version':broken['payload']['releaseVersion']='0.1.0'
            if mutation=='host':artifact['url']='https://other.example/native/owned.zip'
            if mutation=='loopback':artifact['url']='https://127.0.0.1/native/owned.zip'
            if mutation=='hash':artifact['sha256']='0'*64
            if mutation=='size':artifact['size']=4
            if mutation=='sha512':artifact['sha512']='invalid'
            with self.subTest(mutation=mutation),self.assertRaises(RuntimeError):
                live.validate_live_manifest(broken,package)

    def test_current_runtime_requires_every_exact_candidate_file(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);(root/'orbitchat.exe').write_bytes(b'current')
            expected={'orbitchat.exe':b'current'};live.verify_runtime(root,expected)
            (root/'unknown.txt').write_text('preserve unknown namespace')
            with self.assertRaises(RuntimeError):live.verify_runtime(root,expected)
            (root/'unknown.txt').unlink();(root/'orbitchat.exe').write_bytes(b'changed')
            with self.assertRaises(RuntimeError):live.verify_runtime(root,expected)


class RetainedRecoveryTests(unittest.TestCase):
    def fixture(self,scratch):
        local=scratch/'LocalAppData';programs=local/'Programs';install_root=programs/'owned-live';runtime=install_root/'runtime'
        runtime.mkdir(parents=True);uninstall=install_root/'uninstall';uninstall.mkdir()
        app=runtime/'orbitchat.exe';app.write_bytes(b'owned application')
        uninstaller=uninstall/'unins000.exe';uninstaller.write_bytes(b'owned signed uninstaller')
        marker={'version':'0.1.1','files':[{'path':'orbitchat.exe','size':len(app.read_bytes()),'sha256':driver.sha(app)}]}
        marker_path=runtime/'native-install.json';marker_path.write_text(json.dumps(marker))
        report=scratch/'report';report.mkdir();profile=report/'owned-profile';profile.mkdir()
        (profile/'sentinel.txt').write_text('preserve owned profile');(report/'lifecycle').mkdir()
        policy=report/'public.json';policy.write_text(json.dumps({'profile':'private-self-signed','source':live.LIVE_SOURCE}))
        authority=report/'authority.exe';authority.write_bytes(b'owned authority')
        pins={**driver.HISTORICAL_PINS,'OrbitChat-Uninstall-0.1.0-x86_64.exe':driver.sha(uninstaller)}
        identity={'uninstaller_sha256':driver.sha(uninstaller),'shortcut_sha256':'a'*64,
                  'shortcut_target':str(app),'registration_version':'0.1.1'}
        record={'kind':'live-installed-update','status':'FAIL','source_state':'clean','source_head':CURRENT_HEAD,
                'install_root':str(install_root),'setup_started':True,'installer_identity':{**identity,'registration_version':'0.1.0'},
                'recovery_context':{'fresh_root':True,'registration_absent':True,'shortcuts_absent':True,
                    'install_root':str(install_root),'setup_sha256':pins['OrbitChat-Setup-0.1.0-x86_64.exe'],
                    'native_marker_sha256s':[driver.sha(marker_path)],'public_trust_path':str(policy),
                    'public_trust_sha256':driver.sha(policy),'authority_tool':str(authority),'authority_sha256':driver.sha(authority)}}
        manifest=report/'manifest.json';manifest.write_text(json.dumps(record))
        return local,programs,install_root,manifest,record,pins,identity

    def test_cleanup_plan_requires_fresh_root_marker_and_original_installer_identity(self):
        self.assertTrue(hasattr(live,'failure_cleanup_plan'),'Failure recovery must verify ownership before uninstall')
        with tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
            _,programs,install_root,_,record,pins,identity=self.fixture(Path(temporary))
            with patch.object(live.harness,'HISTORICAL_PINS',pins),patch.object(live.harness,'installed_windows_identity',return_value=identity):
                plan=live.failure_cleanup_plan(record,programs)
                self.assertEqual(plan['uninstaller'],install_root/'uninstall/unins000.exe')
                for mutation in ['not-fresh','marker','identity','outside']:
                    broken=copy.deepcopy(record)
                    if mutation=='not-fresh':broken['recovery_context']['fresh_root']=False
                    if mutation=='marker':broken['recovery_context']['native_marker_sha256s']=['0'*64]
                    if mutation=='identity':broken['installer_identity']['shortcut_sha256']='b'*64
                    if mutation=='outside':broken['install_root']=str(programs.parent/'external')
                    with self.subTest(mutation=mutation),self.assertRaises(RuntimeError):
                        live.failure_cleanup_plan(broken,programs)

    def test_unknown_runtime_state_is_retained_with_guarded_retry_and_no_uninstaller(self):
        self.assertTrue(hasattr(live,'cleanup_retained_report'),'Retained failures need an executable guarded recovery command')
        with tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
            local,_,install_root,manifest,_,pins,identity=self.fixture(Path(temporary))
            unknown=install_root/'runtime/unknown.txt';unknown.write_text('preserve unknown bytes')
            with patch.dict(os.environ,{'LOCALAPPDATA':str(local)}),patch.object(live.harness,'HISTORICAL_PINS',pins), \
                    patch.object(live.harness,'installed_windows_identity',return_value=identity),patch.object(live.subprocess,'run') as child:
                self.assertEqual(live.cleanup_retained_report(manifest),1)
            child.assert_not_called()
            result=json.loads(manifest.read_text())
            self.assertEqual(result['recovery']['status'],'RETAINED')
            self.assertEqual(result['recovery']['command'][-2:],['--cleanup-report',str(manifest)])
            self.assertEqual(unknown.read_text(),'preserve unknown bytes')
            self.assertEqual((manifest.parent/'owned-profile/sentinel.txt').read_text(),'preserve owned profile')

    def test_changed_registration_is_never_uninstalled(self):
        self.assertTrue(hasattr(live,'cleanup_retained_report'),'Retained failures need bounded recovery')
        with tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
            local,_,install_root,manifest,_,pins,_=self.fixture(Path(temporary))
            with patch.dict(os.environ,{'LOCALAPPDATA':str(local)}),patch.object(live.harness,'HISTORICAL_PINS',pins), \
                    patch.object(live.harness,'installed_windows_identity',side_effect=RuntimeError('Registration belongs elsewhere')), \
                    patch.object(live.subprocess,'run') as child:
                self.assertEqual(live.cleanup_retained_report(manifest),1)
            child.assert_not_called();self.assertTrue((install_root/'runtime/orbitchat.exe').is_file())

    def test_guarded_cleanup_verifies_signature_then_uninstalls_only_owned_state(self):
        self.assertTrue(hasattr(live,'cleanup_retained_report'),'Retained failures need bounded recovery')
        with tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
            local,_,install_root,manifest,_,pins,identity=self.fixture(Path(temporary));commands=[]
            def child(command,**kwargs):
                commands.append(command)
                if Path(command[0]).name=='unins000.exe':
                    for name in ['orbitchat.exe','native-install.json']:(install_root/'runtime'/name).unlink()
                    (install_root/'runtime').rmdir()
                return live.subprocess.CompletedProcess(command,0,stdout='owned child complete',stderr='')
            with patch.dict(os.environ,{'LOCALAPPDATA':str(local)}),patch.object(live.harness,'HISTORICAL_PINS',pins), \
                    patch.object(live.harness,'installed_windows_identity',return_value=identity), \
                    patch.object(live.harness,'wait_windows_installation_idle',return_value=0), \
                    patch.object(live.harness,'installed_windows_clean_namespace'),patch.object(live.subprocess,'run',side_effect=child):
                self.assertEqual(live.cleanup_retained_report(manifest),0)
            self.assertEqual(commands[0][1:3],['verify-windows-file','--config'])
            self.assertEqual(commands[0][-2:],['--file',str(install_root/'uninstall/unins000.exe')])
            self.assertEqual(commands[1],[str(install_root/'uninstall/unins000.exe'),'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'])
            self.assertEqual(json.loads(manifest.read_text())['recovery']['status'],'CLEANED')
            self.assertEqual((manifest.parent/'owned-profile/sentinel.txt').read_text(),'preserve owned profile')

    def test_signature_failure_or_busy_lock_retains_state_without_starting_uninstaller(self):
        for failure in ['signature','busy-lock']:
            with self.subTest(failure=failure),tempfile.TemporaryDirectory(dir=SCRIPTS.parent/'artifacts') as temporary:
                local,_,install_root,manifest,_,pins,identity=self.fixture(Path(temporary));commands=[]
                def child(command,**kwargs):
                    commands.append(command)
                    return live.subprocess.CompletedProcess(command,1 if failure=='signature' else 0,stdout='',stderr='owned check')
                with patch.dict(os.environ,{'LOCALAPPDATA':str(local)}),patch.object(live.harness,'HISTORICAL_PINS',pins), \
                        patch.object(live.harness,'installed_windows_identity',return_value=identity), \
                        patch.object(live.harness,'wait_windows_installation_idle',side_effect=TimeoutError('Owned installation busy')), \
                        patch.object(live.subprocess,'run',side_effect=child):
                    self.assertEqual(live.cleanup_retained_report(manifest),1)
                self.assertEqual(len(commands),1)
                self.assertEqual(Path(commands[0][0]).name,'authority.exe')
                self.assertEqual(json.loads(manifest.read_text())['recovery']['status'],'RETAINED')
                self.assertEqual((install_root/'runtime/orbitchat.exe').read_bytes(),b'owned application')


if __name__ == "__main__":
    unittest.main()
