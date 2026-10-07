"""One installed N -> current N+1 update through the real pinned Ghostdrive feed.

Uses the normal compiled private updater and offscreen lifecycle diagnostics.
No local server, custom CA, DNS/source override, signing key or fixture transport.
"""
import argparse
import base64
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import urllib.request
import urllib.parse
import uuid

NATIVE=Path(__file__).resolve().parents[1]
REPOSITORY=NATIVE.parents[1]
LIVE_SOURCE='https://ghostdrive.zapto.org/native/'
LIVE_MANIFEST=LIVE_SOURCE+'native-update-manifest.json'
spec=importlib.util.spec_from_file_location('live_update_harness',NATIVE/'scripts/actual-update-e2e.py')
harness=importlib.util.module_from_spec(spec);spec.loader.exec_module(harness)


def argument_parser():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['series','prebuilt-series','private-policy','authority-tool','installed-setup']:
        parser.add_argument('--'+name)
    parser.add_argument('--cleanup-report',type=Path,help='Guarded recovery of only the fresh installation recorded in this owned failed manifest')
    parser.add_argument('--expected-manifest-sha256',help='Optional exact published public manifest byte pin')
    parser.add_argument('--install-root',type=Path,help='New owned root under per-user Programs')
    return parser


def runtime_environment(install,root):
    prefixes=('GST_','SLINT_','SYSTEM_DEPS_','ORBITCHAT_','SIGNING_')
    transport={'SSL_CERT_FILE','SSL_CERT_DIR','REQUESTS_CA_BUNDLE','CURL_CA_BUNDLE',
               'HTTP_PROXY','HTTPS_PROXY','ALL_PROXY','NO_PROXY'}
    environment={key:value for key,value in os.environ.items()
                 if not key.upper().startswith(prefixes) and key.upper() not in transport}
    environment.update(DISABLE_TELEMETRY='1',PATH=str(install)+os.pathsep+str(Path(os.environ['SystemRoot'])/'System32'),
                       GST_REGISTRY=str(root/'gst-registry.bin'))
    return environment


def live_configuration(root,evidence):
    return {'root':str(root),'evidence':str(evidence),'target_version':'0.1.1',
            'expect_failure':False,'fail_startup_version':None,'startup_delay_ms':0,
            'isolated_installer_feed':False}


def validate_live_manifest(envelope,package):
    payload=envelope.get('payload',{})
    artifact=payload.get('artifacts',{}).get('windows-zip',{})
    url=urllib.parse.urlparse(artifact.get('url',''))
    if (payload.get('schemaVersion')!=2 or payload.get('releaseVersion')!='0.1.1' or
            url.scheme!='https' or url.hostname!='ghostdrive.zapto.org' or url.port not in (None,443) or
            url.username is not None or url.password is not None or url.query or url.fragment or
            not url.path.startswith('/native/') or not url.path.endswith('.zip') or
            artifact.get('size')!=len(package) or artifact.get('sha256')!=hashlib.sha256(package).hexdigest() or
            artifact.get('sha512')!=base64.b64encode(hashlib.sha512(package).digest()).decode()):
        raise RuntimeError('LIVE manifest does not identify the exact current 0.1.1 Windows package on pinned Ghostdrive')
    return artifact


def verify_runtime(install,files):
    actual={path.relative_to(install).as_posix() for path in install.rglob('*') if path.is_file()}
    if actual!=set(files):raise RuntimeError('Current runtime inventory differs from the exact candidate')
    for name,data in files.items():
        if harness.sha(install/name)!=hashlib.sha256(data).hexdigest():
            raise RuntimeError('Current installed runtime differs from candidate: '+name)


def retained_recovery(record,manifest):
    return {'status':'RETAINED','installation_root':record['install_root'],
            'profile_and_evidence_preserved':True,'owner_pid':record.get('owner_pid'),
            'lifecycle_evidence':str(manifest.parent/'lifecycle'),
            'command':[sys.executable,str(Path(__file__).resolve()),'--cleanup-report',str(manifest)],
            'action':'Allow the documented owned lifecycle processes to settle, then run this guarded cleanup command. '
                     'If ownership, hashes, namespace or locks differ, preserve state and inspect the cited evidence; '
                     'do not delete registry entries, shortcuts, profiles or unknown files.'}


def failure_cleanup_plan(record,programs):
    """Verify every ownership boundary before returning an executable uninstaller."""
    context=record.get('recovery_context',{})
    install_root=Path(record['install_root']).absolute();programs=programs.resolve()
    if (record.get('kind')!='live-installed-update' or record.get('source_state')!='clean' or
            record.get('setup_started') is not True or
            any(context.get(name) is not True for name in ['fresh_root','registration_absent','shortcuts_absent']) or
            context.get('install_root')!=str(install_root) or install_root.resolve()!=install_root or
            not install_root.is_relative_to(programs) or install_root==programs or
            context.get('setup_sha256')!=harness.HISTORICAL_PINS['OrbitChat-Setup-0.1.0-x86_64.exe']):
        raise RuntimeError('Cleanup lacks the exact fresh owned root and qualified Setup preflight')
    install=install_root/'runtime'
    for path in [install_root,*install_root.rglob('*')]:
        if path.is_symlink() or getattr(path.lstat(),'st_file_attributes',0)&0x400:
            raise RuntimeError('Cleanup namespace contains a redirect; preserve it')
    marker_path=install/'native-install.json'
    if harness.sha(marker_path) not in context.get('native_marker_sha256s',[]):
        raise RuntimeError('Cleanup runtime marker is not the qualified baseline/current marker')
    marker=json.loads(marker_path.read_text())
    expected={entry['path'] for entry in marker['files']}|{'native-install.json'}
    actual={path.relative_to(install).as_posix() for path in install.rglob('*') if path.is_file()}
    if actual!=expected:raise RuntimeError('Cleanup runtime has missing/unknown files; preserve it')
    for entry in marker['files']:
        path=install/entry['path']
        if path.stat().st_size!=entry['size'] or harness.sha(path)!=entry['sha256']:
            raise RuntimeError('Cleanup runtime bytes changed; preserve them')
    identity=harness.installed_windows_identity(install_root)
    expected_uninstaller=harness.HISTORICAL_PINS['OrbitChat-Uninstall-0.1.0-x86_64.exe']
    if (identity.get('registration_version')!=marker['version'] or identity.get('uninstaller_sha256')!=expected_uninstaller or
            (record.get('installer_identity') is not None and not harness.installer_identity_preserved(identity,record['installer_identity'],marker['version']))):
        raise RuntimeError('Cleanup registry/shortcut/uninstaller identity differs; preserve it')
    uninstallers=list((install_root/'uninstall').glob('unins*.exe'))
    if len(uninstallers)!=1 or harness.sha(uninstallers[0])!=expected_uninstaller:
        raise RuntimeError('Cleanup lacks the exact qualified signed uninstaller')
    authority=Path(context['authority_tool']);policy=Path(context['public_trust_path'])
    if harness.sha(authority)!=context['authority_sha256'] or harness.sha(policy)!=context['public_trust_sha256']:
        raise RuntimeError('Cleanup authority/public policy changed; preserve state')
    public=json.loads(policy.read_text())
    if public.get('profile')!='private-self-signed' or public.get('source')!=LIVE_SOURCE:
        raise RuntimeError('Cleanup public policy is not the compiled private Ghostdrive policy')
    return {'install_root':install_root,'uninstaller':uninstallers[0],'authority':authority,'policy':policy}


def cleanup_retained_report(manifest):
    """Explicit recovery never edits registration/files directly or stops arbitrary PIDs."""
    manifest=manifest.resolve();artifacts=(NATIVE/'artifacts').resolve()
    if not manifest.is_relative_to(artifacts) or manifest.name!='manifest.json':
        raise RuntimeError('Cleanup report must be an owned native/artifacts manifest.json')
    record=json.loads(manifest.read_text())
    recovery=retained_recovery(record,manifest)
    recovery['checks']=record.get('recovery',{}).get('checks',[])
    record['recovery']=recovery
    def save():manifest.write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
    def run(command,environment):
        log=manifest.parent/f'recovery-{len(recovery["checks"])+1:02d}.log'
        result=subprocess.run(list(map(str,command)),cwd=manifest.parent,env=environment,capture_output=True,text=True,
                              timeout=240,creationflags=subprocess.CREATE_NO_WINDOW)
        log.write_text(result.stdout+result.stderr,encoding='utf-8');harness.sanitized_log(log,log)
        recovery['checks'].append({'command':list(map(str,command)),'exit_code':result.returncode,'log':log.name});save()
        if result.returncode:raise RuntimeError('Guarded cleanup child failed; see '+log.name)
    save()
    try:
        plan=failure_cleanup_plan(record,(Path(os.environ['LOCALAPPDATA'])/'Programs'))
        environment=runtime_environment(plan['install_root']/'runtime',manifest.parent/'owned-profile')
        run([plan['authority'],'verify-windows-file','--config',plan['policy'],'--file',plan['uninstaller']],environment)
        recovery['lock_release_before_cleanup_seconds']=harness.wait_windows_installation_idle(plan['install_root'])
        # Recheck registry, exact bytes and namespace after waiting/verifying.
        plan=failure_cleanup_plan(record,(Path(os.environ['LOCALAPPDATA'])/'Programs'))
        run([plan['uninstaller'],'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'],environment)
        recovery['lock_release_after_cleanup_seconds']=harness.wait_windows_installation_idle(plan['install_root'])
        if (plan['install_root']/'runtime').exists():raise RuntimeError('Guarded cleanup retained managed runtime')
        harness.installed_windows_clean_namespace()
        recovery['status']='CLEANED';save()
        print('Owned failed LIVE installation uninstalled; profile and evidence retained')
        return 0
    except Exception as error:
        recovery['reason']=str(error);save()
        print('Owned LIVE recovery retained state: '+str(error),file=sys.stderr)
        return 1


def main():
    parser=argument_parser();args=parser.parse_args()
    if os.name!='nt' or os.environ.get('GITHUB_ACTIONS')=='true':raise RuntimeError('LIVE acceptance is local Windows only')
    if args.cleanup_report:
        if any(getattr(args,name) is not None for name in ['series','prebuilt_series','private_policy','authority_tool','installed_setup','install_root','expected_manifest_sha256']):
            parser.error('--cleanup-report is a separate guarded recovery mode')
        return cleanup_retained_report(args.cleanup_report)
    for name in ['series','prebuilt_series','private_policy','authority_tool','installed_setup']:
        if getattr(args,name) is None:parser.error('--'+name.replace('_','-')+' is required for LIVE acceptance')
    head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPOSITORY,text=True).strip()
    if subprocess.check_output(['git','status','--porcelain'],cwd=REPOSITORY,text=True).strip():
        raise RuntimeError('LIVE acceptance requires the exact clean committed current source')
    policy_path=Path(args.private_policy).resolve()
    policy=json.loads(policy_path.read_text())
    if policy.get('profile')!='private-self-signed' or policy.get('source')!=LIVE_SOURCE:
        raise RuntimeError('LIVE acceptance requires the exact compiled private Ghostdrive policy')
    origin,packages=harness.load_prebuilt_packages(NATIVE/'artifacts'/args.prebuilt_series,head,policy,True,'windows')
    if origin.get('kind')!='qualified-update-pair':raise RuntimeError('LIVE requires the independently qualified historical/current pair')
    setup=Path(args.installed_setup).resolve()
    setup_pin=origin['validated_historical_producer']['pins']['OrbitChat-Setup-0.1.0-x86_64.exe']
    if harness.sha(setup)!=setup_pin:raise RuntimeError('LIVE baseline Setup differs from the historical producer')
    candidate_entry,candidate=next((entry,path) for entry,path in packages if entry['version']=='0.1.1')
    package=candidate.read_bytes()
    if hashlib.sha256(package).hexdigest()!=candidate_entry['sha256']:raise RuntimeError('Candidate bytes changed before LIVE snapshot')
    files,version,identity=harness.inspect_windows_package(io.BytesIO(package),policy)
    if version!='0.1.1':raise RuntimeError('LIVE candidate is not the actual current product version')
    if args.expected_manifest_sha256 and not re.fullmatch('[0-9a-f]{64}',args.expected_manifest_sha256):
        raise RuntimeError('Expected manifest pin must be lowercase SHA256')
    with urllib.request.urlopen(LIVE_MANIFEST,timeout=30) as response:
        if response.geturl()!=LIVE_MANIFEST:raise RuntimeError('LIVE canonical manifest redirected')
        public_bytes=response.read(256*1024+1)
    if len(public_bytes)>256*1024:raise RuntimeError('LIVE public manifest exceeds the bound')
    public_hash=hashlib.sha256(public_bytes).hexdigest()
    if args.expected_manifest_sha256 and public_hash!=args.expected_manifest_sha256:
        raise RuntimeError('LIVE manifest bytes differ from the published pin')
    envelope=json.loads(public_bytes);artifact=validate_live_manifest(envelope,package)
    harness.installed_windows_clean_namespace()
    programs=(Path(os.environ['LOCALAPPDATA'])/'Programs').resolve()
    install_root=args.install_root.resolve() if args.install_root else programs/('OrbitChat-Live-Acceptance-'+uuid.uuid4().hex)
    if not install_root.is_relative_to(programs) or install_root==programs or install_root.exists():
        raise RuntimeError('LIVE needs a fresh owned root inside per-user Programs')
    report=(NATIVE/'artifacts'/args.series).resolve()
    if not report.is_relative_to((NATIVE/'artifacts').resolve()) or report==(NATIVE/'artifacts').resolve():
        raise RuntimeError('LIVE evidence must remain under owned native/artifacts')
    report.mkdir(parents=True,exist_ok=False)
    root=report/'owned-profile';root.mkdir()
    evidence=report/'lifecycle';evidence.mkdir()
    install=install_root/'runtime'
    environment=runtime_environment(install,root)
    authority=Path(args.authority_tool).resolve()
    record={'source':'local-process','source_head':head,'source_state':'clean','platform':'windows','kind':'live-installed-update',
            'private_self_signed':True,'fixture_trust':False,'production_signature':False,'transport':'normal compiled HTTPS updater',
            'isolated_installer_feed':False,'source_url':LIVE_SOURCE,'manifest_sha256':public_hash,'artifact_url':artifact['url'],
            'candidate_sha256':candidate_entry['sha256'],'prepared_provenance':origin,'install_root':str(install_root),'checks':[]}
    baseline_receipt=Path(origin['validated_historical_producer']['root'])/'installer-payload-receipt.json'
    if harness.sha(baseline_receipt)!=harness.HISTORICAL_PINS['installer-payload-receipt.json']:
        raise RuntimeError('Historical receipt changed before recovery pins were recorded')
    record['recovery_context']={'fresh_root':True,'registration_absent':True,'shortcuts_absent':True,
        'install_root':str(install_root),'setup_sha256':setup_pin,
        'native_marker_sha256s':[json.loads(baseline_receipt.read_text())['native_marker_sha256'],
                                hashlib.sha256(files['native-install.json']).hexdigest()],
        'public_trust_path':str(policy_path),'public_trust_sha256':harness.sha(policy_path),
        'authority_tool':str(authority),'authority_sha256':harness.sha(authority)}
    def save():
        (report/'manifest.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
    def run(command):
        log=report/f'{len(record["checks"])+1:02d}.log'
        result=subprocess.run(list(map(str,command)),cwd=root,env=environment,capture_output=True,text=True,timeout=240,
                              creationflags=subprocess.CREATE_NO_WINDOW)
        log.write_text(result.stdout+result.stderr,encoding='utf-8');harness.sanitized_log(log,log)
        record['checks'].append({'command':list(map(str,command)),'exit_code':result.returncode,'log':log.name});save()
        if result.returncode:raise RuntimeError('Owned LIVE child failed; see '+log.name)
        return result.stdout
    def verify_signature(path):
        run([authority,'verify-windows-file','--config',policy_path,'--file',path])
    save();(report/'live-manifest.json').write_bytes(public_bytes)
    try:
        owned_setup=report/'baseline-setup.exe';shutil.copy2(setup,owned_setup)
        if harness.sha(owned_setup)!=setup_pin:raise RuntimeError('Baseline Setup changed during snapshot')
        verify_signature(owned_setup)
        harness.installed_windows_clean_namespace()
        if install_root.exists():raise RuntimeError('Fresh LIVE installation root changed before Setup')
        record['setup_started']=True;save()
        run([owned_setup,'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/TASKS=',f'/DIR={install_root}'])
        if json.loads((install/'native-install.json').read_text())['version']!='0.1.0':
            raise RuntimeError('Historical Setup did not install the qualified N runtime')
        installer_identity=harness.installed_windows_identity(install_root)
        record['installer_identity']=installer_identity;save()
        if installer_identity['registration_version']!='0.1.0':raise RuntimeError('Historical Installed Apps version differs')
        if installer_identity['uninstaller_sha256']!=origin['validated_historical_producer']['pins']['OrbitChat-Uninstall-0.1.0-x86_64.exe']:
            raise RuntimeError('Historical signed uninstaller differs')
        for name in ['orbitchat.exe','orbitchat-update.exe']:
            verify_signature(install/name)
            if json.loads(run([install/name,'--build-info']))['version']!='0.1.0':
                raise RuntimeError('Actual baseline executable version differs')
        profile=root/'profiles/default'/hashlib.sha256(b'http://127.0.0.1:9/api/v1/').hexdigest()
        profile.mkdir(parents=True,exist_ok=False)
        sentinel=profile/'owned-live-preservation.txt';sentinel.write_text('Owned LIVE profile preserved')
        config=root/'fixture.json';config.write_text(json.dumps(live_configuration(root,evidence)),encoding='utf-8')
        owner_log=root/'owner-raw.log'
        with owner_log.open('w',encoding='utf-8') as log:
            owner=subprocess.Popen([str(install/'orbitchat.exe'),'--fixture-update',str(config)],cwd=install,env=environment,
                                   stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
            record['owner_pid']=owner.pid;save()
            try:
                owner_code=owner.wait(timeout=240)
            except subprocess.TimeoutExpired:
                harness.stop_owned_fixture_children(install,evidence)
                if owner.poll() is None:owner.kill();owner.wait(timeout=10)
                raise
            finally:
                owner._handle.Close()
        harness.sanitized_log(owner_log,owner_log);shutil.copy2(owner_log,evidence/'owner.log')
        record['checks'].append({'command':[str(install/'orbitchat.exe'),'--fixture-update',str(config)],'pid':owner.pid,
                                 'exit_code':owner_code,'log':'lifecycle/owner.log'});save()
        if owner_code!=0:raise RuntimeError('Actual installed LIVE update owner failed')
        harness.wait_for(lambda:(evidence/'0.1.1-exited.json').is_file())
        ready=json.loads((evidence/'0.1.1-ready.json').read_text())
        exited=json.loads((evidence/'0.1.1-exited.json').read_text())
        previous=json.loads((evidence/'0.1.0-exited.json').read_text())
        if (ready['version']!='0.1.1' or ready['pid']==owner.pid or exited['pid']!=ready['pid'] or
                ready.get('profile_lock_held') is not True or exited.get('profile_lock_held') is not False or
                ready.get('update_trust_identity')!=identity['application']['update_trust_identity'] or
                any(Path(value['profile_root']).resolve()!=profile.resolve() for value in [ready,exited,previous]) or
                previous['pid']!=owner.pid):
            raise RuntimeError('LIVE restart did not acknowledge the actual candidate/profile identity')
        journals=list(install_root.glob('.orbitchat-update-*/journal.json'))
        if len(journals)!=1:raise RuntimeError('LIVE expected one actual owned update transaction')
        transaction=journals[0].parent
        harness.wait_for(lambda:json.loads(journals[0].read_text()).get('phase')=='complete')
        harness.wait_for(lambda:(transaction/'startup-exit.json').is_file())
        process_exit=json.loads((transaction/'startup-exit.json').read_text())
        if process_exit.get('pid')!=ready['pid'] or process_exit.get('version')!='0.1.1' or process_exit.get('exit_code')!=0:
            raise RuntimeError('LIVE candidate exit was not measured as zero from the owned process handle')
        observed_manifest=json.loads((transaction/'manifest.json').read_text())
        if observed_manifest!=envelope:raise RuntimeError('Actual compiled updater consumed a different LIVE signed manifest')
        for name in ['journal.json','helper-ready.json','startup-ready.json','startup-exit.json','manifest.json']:
            shutil.copy2(transaction/name,evidence/name)
        verify_runtime(install,files)
        for name in ['orbitchat.exe','orbitchat-update.exe']:
            verify_signature(install/name)
            if json.loads(run([install/name,'--build-info']))['version']!='0.1.1':
                raise RuntimeError('Actual current executable version differs')
        if not harness.installer_identity_preserved(harness.installed_windows_identity(install_root),installer_identity,'0.1.1') or sentinel.read_text()!='Owned LIVE profile preserved':
            raise RuntimeError('LIVE update changed installer identity or owned profile')
        record.update(runtime_version='0.1.1',original_installer_version=installer_identity['registration_version'],owner_exit_code=owner_code,
                      restarted_pid=ready['pid'],startup_process_exit=process_exit,installer_identity_preserved=True,
                      profile_preserved=True,current_marker_sha256=harness.sha(install/'native-install.json'))
        record['updater_lock_release_seconds']=harness.wait_windows_installation_idle(install_root)
        uninstallers=list((install_root/'uninstall').glob('unins*.exe'))
        if len(uninstallers)!=1:raise RuntimeError('Owned signed uninstaller is missing')
        verify_signature(uninstallers[0])
        run([uninstallers[0],'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'])
        record['uninstaller_lock_release_seconds']=harness.wait_windows_installation_idle(install_root)
        if install.exists() or sentinel.read_text()!='Owned LIVE profile preserved':
            raise RuntimeError('LIVE uninstall retained managed runtime or lost the profile')
        harness.installed_windows_clean_namespace()
        if (subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPOSITORY,text=True).strip()!=head or
                subprocess.check_output(['git','status','--porcelain'],cwd=REPOSITORY,text=True).strip()):
            raise RuntimeError('Current source changed during LIVE acceptance')
        record.update(installed_uninstall_complete=True,status='PASS');save()
    except Exception as error:
        owner_log=root/'owner-raw.log'
        if owner_log.is_file():
            harness.sanitized_log(owner_log,owner_log);shutil.copy2(owner_log,evidence/'owner.log')
        record.update(status='FAIL',reason=str(error))
        record['recovery']=retained_recovery(record,report/'manifest.json')
        try:failure_cleanup_plan(record,programs)
        except Exception as ownership_error:record['recovery']['ownership_check']=str(ownership_error)
        else:record['recovery']['ownership_check']='verified; guarded command rechecks before execution'
        save()
        print('LIVE failure retained owned state. Guarded recovery command: '+subprocess.list2cmdline(record['recovery']['command']),file=sys.stderr)
        raise
    print('PASS: installed historical N updated through real Ghostdrive to current 0.1.1; actual readiness/exit, exact runtime, installer/profile preservation and uninstall')
    return 0


if __name__=='__main__':raise SystemExit(main())
