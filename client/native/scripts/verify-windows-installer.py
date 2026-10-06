"""Actual silent Windows Setup lifecycle, using headless native diagnostics only.

Refuses an existing OrbitChat installer registration/root/shortcut. No user data
is read: a uniquely owned sentinel is preserved across upgrade and uninstall.
"""
import argparse
import ctypes
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import uuid
import winreg

NATIVE=Path(__file__).resolve().parents[1]
APP_ID='{06A61DE5-408C-46E3-8688-98F6C342A80A}_is1'
REGISTRY='Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\'+APP_ID
_spec=importlib.util.spec_from_file_location('installer_harness_sanitizer',NATIVE/'scripts/actual-update-e2e.py')
_harness=importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_harness)

def registration():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,REGISTRY,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as key:
            return {name:winreg.QueryValueEx(key,name)[0] for name in ['DisplayName','DisplayVersion','Publisher','InstallLocation','UninstallString']}
    except FileNotFoundError:
        return None


def legacy_parent_negative(setup, output, public_trust, authority_tool):
    """Prove early legacy-parent rejection using only a freshly owned fixture.

    An unexpected baseline install is removed only through the newly created
    signed native uninstaller, after its registration matches this exact root.
    The fake legacy files and the operator's existing Desktop bytes survive.
    """
    output=output.resolve()
    if not output.is_relative_to(NATIVE/'artifacts') or output.exists():
        raise RuntimeError('Legacy-parent evidence requires a new owned artifact directory')
    menu=Path(os.environ['APPDATA'])/'Microsoft/Windows/Start Menu/Programs/OrbitChat/OrbitChat.lnk'
    if registration() is not None or menu.exists():
        raise RuntimeError('Native registration/Start Menu namespace is already owned; preserve it')
    powershell=shutil.which('pwsh')
    desktop=Path(subprocess.check_output([powershell,'-NoProfile','-NonInteractive','-Command',
        "[Environment]::GetFolderPath('Desktop')"],text=True,creationflags=subprocess.CREATE_NO_WINDOW).strip())/'OrbitChat.lnk'
    desktop_hash=hashlib.sha256(desktop.read_bytes()).hexdigest() if desktop.is_file() else None
    output.mkdir(parents=True,exist_ok=False)
    legacy=output/'owned-fake-legacy-parent';legacy.mkdir()
    fake_exe=legacy/'OrbitChat.exe';sentinel=legacy/'owned-legacy-state.txt'
    fake_exe.write_bytes(b'Owned fake legacy binary: never execute or replace.')
    sentinel.write_bytes(b'Owned legacy state: preserve before native preflight.')
    expected={path.name:hashlib.sha256(path.read_bytes()).hexdigest() for path in [fake_exe,sentinel]}
    report={'source':'local-process','kind':'legacy-parent-rejection','source_head':subprocess.check_output(
        ['git','rev-parse','HEAD'],cwd=NATIVE,text=True).strip(),'fixture':str(legacy),'checks':[],
        'legacy_sha256':expected,'existing_desktop_sha256':desktop_hash}
    def save():
        (output/'manifest.json').write_text(json.dumps(report,indent=2)+'\n')
    def run(command, name):
        result=subprocess.run(list(map(str,command)),capture_output=True,text=True,timeout=240,
            cwd=output,env={**os.environ,'DISABLE_TELEMETRY':'1'},creationflags=subprocess.CREATE_NO_WINDOW)
        (output/name).write_text(result.stdout+result.stderr,encoding='utf-8')
        _harness.sanitized_log(output/name,output/name)
        report['checks'].append({'command':list(map(str,command)),'exit_code':result.returncode,'log':name});save()
        return result
    verified=run([authority_tool,'verify-windows-file','--config',public_trust,'--file',setup.resolve()],
        'setup-authority.log')
    if verified.returncode!=0:raise RuntimeError('Legacy rejection proof requires an OS-verified signed Setup')
    result=run([setup.resolve(),'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/TASKS=',
        f'/DIR={legacy}',f'/LOG={output}/setup.log'],'setup-child.log')
    observed=registration()
    # This is test-created native state from the authorized RED baseline, never
    # an automatic legacy uninstall. No unknown/user installation is removed.
    if observed is not None:
        if Path(observed['InstallLocation']).resolve()!=legacy.resolve():
            raise RuntimeError('Unexpected external registration appeared; no cleanup attempted')
        uninstallers=list((legacy/'uninstall').glob('unins*.exe'))
        if len(uninstallers)!=1 or not (legacy/'runtime/native-install.json').is_file():
            raise RuntimeError('Unexpected native fixture namespace; preserve evidence')
        cleanup=run([uninstallers[0],'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',
            f'/LOG={output}/owned-native-cleanup.log'],'owned-native-cleanup-child.log')
        if cleanup.returncode!=0:raise RuntimeError('Owned RED fixture native uninstall failed; preserve evidence')
        report['uninstaller_lock_release_seconds']=_harness.wait_windows_installation_idle(legacy)
    if any(hashlib.sha256((legacy/name).read_bytes()).hexdigest()!=value for name,value in expected.items()):
        raise RuntimeError('Legacy-parent rejection changed the owned legacy fixture bytes')
    current_desktop=hashlib.sha256(desktop.read_bytes()).hexdigest() if desktop.is_file() else None
    if current_desktop!=desktop_hash:raise RuntimeError('Legacy-parent test changed the existing Desktop shortcut')
    if registration() is not None or menu.exists() or (legacy/'runtime').exists():
        raise RuntimeError('Legacy-parent test retained native registration/shortcut/runtime state')
    report['legacy_bytes_preserved']=True;report['existing_desktop_preserved']=True
    report['observed_setup_exit_code']=result.returncode
    report['status']='PASS' if result.returncode!=0 and not (legacy/'.orbitchat-install.lock').exists() else 'FAIL'
    save()
    if report['status']!='PASS':
        raise RuntimeError('Expected early legacy rejection before root mutation; baseline accepted this owned legacy parent')
    print('PASS: legacy-parent rejection preceded runtime/lock/registry/shortcut mutation; existing Desktop preserved')

def argument_parser():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--setup',type=Path,required=True)
    parser.add_argument('--next-setup',type=Path)
    parser.add_argument('--base-version',default='0.1.0',help='Actual version expected from --setup, including reinstall')
    parser.add_argument('--next-version',default='0.1.1',help='Actual version expected from --next-setup; may equal --base-version')
    parser.add_argument('--public-trust',type=Path,required=True)
    parser.add_argument('--authority-tool',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--install-root',type=Path,help='Fresh controlled per-user acceptance root; existing installation is always refused')
    parser.add_argument('--legacy-parent-negative',action='store_true',help='Only the owned fakelegacy early-rejection proof; preserve existing Desktop namespace')
    return parser


def main():
    parser=argument_parser()
    args=parser.parse_args()
    if os.name!='nt' or os.environ.get('GITHUB_ACTIONS')=='true':raise RuntimeError('Local Windows only')
    if args.legacy_parent_negative:
        legacy_parent_negative(args.setup,args.output,args.public_trust,args.authority_tool)
        return
    if args.next_setup is None:parser.error('--next-setup is required for full lifecycle acceptance')
    output=args.output.resolve()
    if not output.is_relative_to(NATIVE/'artifacts'):raise RuntimeError('Evidence must remain under native/artifacts')
    output.mkdir(parents=True,exist_ok=False)
    programs=Path(os.environ['LOCALAPPDATA'])/'Programs'
    install=args.install_root.resolve() if args.install_root else programs/'OrbitChat'
    if not install.is_relative_to(programs.resolve()):raise RuntimeError('Acceptance installation must remain in per-user Programs')
    menu=Path(os.environ['APPDATA'])/'Microsoft/Windows/Start Menu/Programs/OrbitChat/OrbitChat.lnk'
    powershell=Path(shutil.which('pwsh'))
    desktop=Path(subprocess.check_output([powershell,'-NoProfile','-NonInteractive','-Command',"[Environment]::GetFolderPath('Desktop')"],text=True).strip())/'OrbitChat.lnk'
    if registration() is not None or install.exists() or menu.exists() or desktop.exists():
        raise RuntimeError('Existing installer/user shortcuts must be preserved; clean acceptance preflight refused')
    env={k:v for k,v in os.environ.items() if not k.startswith(('GST_','SLINT_','SYSTEM_DEPS_','ORBITCHAT_'))}
    env.update(DISABLE_TELEMETRY='1',PATH=str(Path(os.environ['SystemRoot'])/'System32'))
    source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=NATIVE,text=True).strip()
    report={'source':'local-process','source_head':source,'base_version':args.base_version,'next_version':args.next_version,'checks':[],'observations':[]}
    def save():
        (output/'manifest.json').write_text(json.dumps(report,indent=2)+'\n')
    def run(command,*,failure=False,runtime=False):
        number=len(report['checks'])+1
        process_env=env.copy()
        if runtime:process_env.update(PATH=str(install/'runtime')+os.pathsep+env['PATH'],GST_REGISTRY=str(output/'gst-registry.bin'))
        start=time.monotonic()
        result=subprocess.run(list(map(str,command)),capture_output=True,text=True,env=process_env,cwd=output,timeout=240,creationflags=subprocess.CREATE_NO_WINDOW)
        log=f'{number:02d}.log'
        (output/log).write_text(result.stdout+result.stderr,encoding='utf-8')
        _harness.sanitized_log(output/log,output/log)
        report['checks'].append({'command':list(map(str,command)),'exit_code':result.returncode,'expected_failure':failure,'seconds':round(time.monotonic()-start,3),'log':log})
        save()
        if (result.returncode==0)==failure:raise RuntimeError(f'Unexpected child outcome: {log}')
        return result.stdout
    for setup in [args.setup,args.next_setup]:
        run([args.authority_tool,'verify-windows-file','--config',args.public_trust,'--file',setup.resolve()])
    # Actual OS trust negative checks: no new certificate or store mutation.
    unsigned=output/'unsigned-setup.exe'
    unsigned.write_bytes(args.setup.read_bytes())
    tools=sorted((Path(os.environ['ProgramFiles(x86)'])/'Windows Kits/10/bin').glob('*/x64/signtool.exe'))
    if not tools:raise RuntimeError('Existing Windows SDK SignTool required')
    run([tools[-1],'remove','/s',unsigned])
    run([args.authority_tool,'verify-windows-file','--config',args.public_trust,'--file',unsigned],failure=True)
    tampered=output/'tampered-setup.exe'
    data=bytearray(args.setup.read_bytes());data[128]^=1;tampered.write_bytes(data)
    run([args.authority_tool,'verify-windows-file','--config',args.public_trust,'--file',tampered],failure=True)
    run([args.authority_tool,'verify-windows-file','--config',args.public_trust,'--file',tools[-1]],failure=True)
    sentinel_dir=Path(os.environ['LOCALAPPDATA'])/'orbitchat-native/data/profiles'/('installer-acceptance-'+uuid.uuid4().hex)
    sentinel_dir.mkdir(parents=True,exist_ok=False)
    sentinel=sentinel_dir/'owned-profile-sentinel.txt'
    value=b'Owned installer acceptance profile; preserve through upgrade/uninstall.'
    sentinel.write_bytes(value)
    def preserved():
        if sentinel.read_bytes()!=value:raise RuntimeError('Owned user-data sentinel changed')
    def installed(version,desktop_expected):
        observed=registration()
        if not observed or observed['DisplayName']!='OrbitChat' or observed['DisplayVersion']!=version:raise RuntimeError('Installed Apps identity/version differs')
        marker=json.loads((install/'runtime/native-install.json').read_text())
        if marker['version']!=version:raise RuntimeError('Runtime version differs')
        for entry in marker['files']:
            data=(install/'runtime'/entry['path']).read_bytes()
            if len(data)!=entry['size'] or hashlib.sha256(data).hexdigest()!=entry['sha256']:raise RuntimeError('Installer lost/changed payload: '+entry['path'])
        if not menu.is_file() or desktop.exists()!=desktop_expected:raise RuntimeError('Shortcut presence differs')
        # Read shortcuts via COM without opening a GUI, and verify their target.
        script="$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:OC_SHORTCUT); @{target=$s.TargetPath;directory=$s.WorkingDirectory}|ConvertTo-Json -Compress"
        for link in [menu]+([desktop] if desktop_expected else []):
            link_env={**env,'OC_SHORTCUT':str(link)}
            result=subprocess.run([powershell,'-NoProfile','-NonInteractive','-Command',script],env=link_env,capture_output=True,text=True,check=True,creationflags=subprocess.CREATE_NO_WINDOW)
            info=json.loads(result.stdout)
            if Path(info['target'])!=install/'runtime/orbitchat.exe':raise RuntimeError('Shortcut target differs')
        for name in ['orbitchat.exe','orbitchat-update.exe']:
            run([args.authority_tool,'verify-windows-file','--config',args.public_trust,'--file',install/'runtime'/name])
            info=json.loads(run([install/'runtime'/name,'--build-info'],runtime=True))
            if info['version']!=version:raise RuntimeError('Actual installed executable version differs')
        run([install/'runtime/orbitchat.exe','--verify-ui'],runtime=True)
        run([install/'runtime/orbitchat.exe','--verify-media'],runtime=True)
        uninstallers=list((install/'uninstall').glob('unins*.exe'))
        if len(uninstallers)!=1:raise RuntimeError('Unique uninstaller missing')
        run([args.authority_tool,'verify-windows-file','--config',args.public_trust,'--file',uninstallers[0]])
        preserved()
        report['observations'].append({'installed_version':version,'registration':observed,'start_menu':str(menu),'desktop':desktop_expected,'payload_files_verified':len(marker['files']),'user_data_preserved':True})
        save()
        return uninstallers[0]
    def setup(path,tasks,*,failure=False):
        run([path.resolve(),'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',f'/DIR={install}',f'/TASKS={tasks}',f'/LOG={output}/setup-{len(report["checks"])}.log'],failure=failure)
    def uninstall(path):
        run([path,'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',f'/LOG={output}/uninstall-{len(report["checks"])}.log'])
        report['observations'].append({'uninstaller_lock_release_seconds':_harness.wait_windows_installation_idle(install)})
        save()
        if (install/'runtime').exists() or menu.exists() or desktop.exists() or registration() is not None:raise RuntimeError('Uninstall retained managed runtime/shortcuts/registration')
        preserved()
    setup(args.setup,'desktopicon')
    uninstaller=installed(args.base_version,True)
    original_marker=(install/'runtime/native-install.json').read_bytes()
    original_app=(install/'runtime/orbitchat.exe').read_bytes()
    def rejected_uninstall():
        run([uninstaller,'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',f'/LOG={output}/rejected-uninstall-{len(report["checks"])}.log'],failure=True)
        if (install/'runtime/native-install.json').read_bytes()!=original_marker or registration() is None or not menu.exists():raise RuntimeError('Rejected uninstall modified owned installation state')
    unknown=install/'runtime/owned-negative-unknown.txt'
    unknown.write_text('Unknown namespace must survive rejected uninstall')
    rejected_uninstall()
    if not unknown.is_file():raise RuntimeError('Rejected uninstall deleted an unknown file')
    unknown.unlink()
    modified=bytearray(original_app);modified[128]^=1
    (install/'runtime/orbitchat.exe').write_bytes(modified)
    try:rejected_uninstall()
    finally:(install/'runtime/orbitchat.exe').write_bytes(original_app)
    for retained in ['.installer-failed','.installer-previous']:
        owned=install/retained;owned.mkdir()
        try:
            setup(args.next_setup,'',failure=True)
            if (install/'runtime/native-install.json').read_bytes()!=original_marker:raise RuntimeError('Retained namespace failure changed the runtime')
        finally:owned.rmdir()
    kernel=ctypes.WinDLL('kernel32',use_last_error=True)
    kernel.CreateFileW.restype=ctypes.c_void_p
    kernel.CreateFileW.argtypes=[ctypes.c_wchar_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_void_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_void_p]
    kernel.CloseHandle.argtypes=[ctypes.c_void_p]
    locked=kernel.CreateFileW(str(install/'runtime/orbitchat.exe'),0x80000000,3,None,3,0,None)
    if locked in (None,ctypes.c_void_p(-1).value):raise ctypes.WinError(ctypes.get_last_error())
    try:rejected_uninstall()
    finally:kernel.CloseHandle(locked)
    run([install/'runtime/orbitchat-update.exe','installer-preflight',install/'runtime',sys.executable],failure=True,runtime=True)
    uninstall(uninstaller)
    setup(args.setup,'')
    installed(args.base_version,False)
    setup(args.next_setup,'')
    uninstaller=installed(args.next_version,False)
    uninstall(uninstaller)
    report['status']='PASS';save()
    # Only the uniquely owned sentinel is removed; never enumerate user data.
    sentinel.unlink();sentinel_dir.rmdir()
    print('PASS: signed Setup, clean install/start/uninstall/reinstall/upgrade and user-data preservation')

if __name__=='__main__':main()
