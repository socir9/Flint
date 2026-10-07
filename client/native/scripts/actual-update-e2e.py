"""Actual native N/N+1 app/helper acceptance; fixture trust, never production signing.

Private Ed25519 material stays in memory/anonymous pipes. TLS PEM private material
stays in a TemporaryDirectory outside the workspace. No host GUI/media is used.
Windows uses complete portable packages. Arch runs only inside a fresh owned
container, with an actual private DBus/polkit authorization for its fixture user.
"""
import argparse
import base64
import ctypes
import hashlib
import http.server
import io
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import signal
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from urllib.parse import urlparse

NATIVE = Path(__file__).resolve().parents[1]
REPOSITORY = NATIVE.parents[1]
KEYGEN = "const c=require('node:crypto');const k=c.generateKeyPairSync('ed25519');process.stdout.write(JSON.stringify({public:k.publicKey.export({type:'spki',format:'der'}).toString('base64'),private:k.privateKey.export({type:'pkcs8',format:'der'}).toString('base64')}));"
HISTORICAL_BASELINE = Path('I:/OrbitChat-Releases/0.1.0-b82ef0c/Windows')
HISTORICAL_SOURCE_SHA = 'b82ef0c4bce584ad473a811c57d57f8b9fa6740d'
HISTORICAL_ARCH_BASELINE = Path('I:/OrbitChat-Releases/0.1.0-b82ef0c/Arch')
HISTORICAL_ARCH_REPORT = Path('I:/orbi chat/.worktrees/windows-native-installer/client/native/artifacts/installer-final-b82ef0c-arch-prepare/manifest.json')
HISTORICAL_ARCH_REPORT_SHA = '1c11e886e347fa96a54b1561e77666bc4d56b2c58003352c68e6720ae54e1d21'
HISTORICAL_ARCH_PACKAGE_SHA = '59188a239974f7d60882ce7440b48e3c1d6d1e2f23817d5cec55f10e5b51c39a'
HISTORICAL_PINS = {
    'installer-source-receipt.json': 'e7d6c370ed5de995b401ac1da29eb523527d4d21f4965c25e4f3955680ca8120',
    'installer-payload-receipt.json': 'fa650d5fa585d6211b5695af0fd2d0032c84cbfbb31d2cc6121c8fe45f21d558',
    'OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip': 'b35a651dc2e3e3bd8d87db5107c1bf4b459aac2002e9ab356da618e602b9b2d9',
    'OrbitChat-Setup-0.1.0-x86_64.exe': '227638cdea4c3931e5a2e8973de08c003eca563a16aa1f056a7fe1239deaa0e1',
    'OrbitChat-Uninstall-0.1.0-x86_64.exe': '1d74e5eb989ac862854b2f4e0e78fac3a97b5be76a4262488fdbac2551bbb9e5',
}


def sha(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(65536), b''):
            h.update(block)
    return h.hexdigest()


def preparation_versions(current_version, current_only, synthetic_pair=False):
    if synthetic_pair and current_only:
        raise RuntimeError('--synthetic-pair cannot package only the current version')
    if current_only:
        return [current_version]
    if current_version != '0.1.0' and not synthetic_pair:
        raise RuntimeError('Current source requires --prepare-current-only or a qualified historical/current prebuilt pair')
    return ['0.1.0', '0.1.1']


def validate_synthetic_pair(args):
    if args.synthetic_pair and any(getattr(args, name, None) for name in (
            'private_policy', 'prepare_current_only', 'prebuilt_series', 'installed_setup',
            'companion_series', 'published_series', 'private_key_stdin',
            'installer_feed_isolation', 'wrong_cert_thumbprint')):
        raise RuntimeError('--synthetic-pair is fixture-only; private, current-only, prebuilt and installed acceptance are separate')


def rewrite_pair_versions(native, version, current_version, synthetic_pair=False):
    """Rewrite only isolated fixture source, with exact app/helper/lock guards."""
    expected = current_version if synthetic_pair else '0.1.0'
    edits = {}
    for file in [native / 'Cargo.toml', native / 'update-helper/Cargo.toml']:
        original = file.read_text()
        package = re.search(r'(?ms)^\[package\]\n(?P<body>.*?)(?=^\[|\Z)', original)
        if package is None:
            raise RuntimeError('Isolated source is missing its package section')
        body, count = re.subn(r'(?m)^version = "' + re.escape(expected) + r'"$',
                             lambda _: f'version = "{version}"', package['body'])
        if count != 1:
            raise RuntimeError('Isolated N/N+1 source version differs from the expected base')
        edits[file] = original[:package.start('body')] + body + original[package.end('body'):]
    lock = native / 'Cargo.lock'
    text = lock.read_text()
    for name in ['orbitchat', 'orbitchat-update']:
        text, count = re.subn(r'(?m)^name = "' + name + r'"\nversion = "' + re.escape(expected) + r'"$',
                             lambda _, name=name: f'name = "{name}"\nversion = "{version}"', text)
        if count != 1:
            raise RuntimeError('Isolated source lock does not match its real package version')
    edits[lock] = text
    for file, text in edits.items():
        file.write_text(text, encoding='utf-8')


def inspect_windows_package(package, public_trust):
    """Reuse the installer boundary's complete native identity/inventory checks."""
    spec=importlib.util.spec_from_file_location('update_package_inspector',NATIVE/'scripts/build-windows-installer.py')
    inspector=importlib.util.module_from_spec(spec);spec.loader.exec_module(inspector)
    return inspector.inspect_package(package,public_trust)


def qualified_historical_baseline(public_trust):
    root=HISTORICAL_BASELINE.resolve()
    for name, expected in HISTORICAL_PINS.items():
        if sha(root/name)!=expected:raise RuntimeError('Qualified historical baseline bytes changed: '+name)
    source=json.loads((root/'installer-source-receipt.json').read_text())
    payload=json.loads((root/'installer-payload-receipt.json').read_text())
    if (source.get('source_sha')!=HISTORICAL_SOURCE_SHA or source.get('clean') is not True or
            source.get('preparation_only') is not False or source.get('kind')!='installer-source'):
        raise RuntimeError('Historical baseline lacks its original clean source receipt')
    package=root/'OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip'
    if (payload.get('version')!='0.1.0' or payload.get('profile')!='private-self-signed' or
            payload.get('preparation_only') is not False or payload.get('compiler_smoke_only') is not False or
            payload.get('installer_source_receipt_sha256')!=HISTORICAL_PINS['installer-source-receipt.json'] or
            payload.get('payload_archive_sha256')!=sha(package)):
        raise RuntimeError('Historical payload receipt/version/source differs')
    files,version,identity=inspect_windows_package(package,public_trust)
    if version!='0.1.0' or identity!=payload.get('native_build_identity') or hashlib.sha256(files['native-install.json']).hexdigest()!=payload.get('native_marker_sha256'):
        raise RuntimeError('Historical package does not match its qualified payload receipt/policy')
    for role,name in [('setup','OrbitChat-Setup-0.1.0-x86_64.exe'),('uninstaller','OrbitChat-Uninstall-0.1.0-x86_64.exe')]:
        if payload.get(role,{}).get('sha256')!=HISTORICAL_PINS[name]:
            raise RuntimeError('Historical installer receipt differs')
    return {'root':str(root),'source_head':source['source_sha'],'pins':dict(HISTORICAL_PINS),
            'setup':str(root/'OrbitChat-Setup-0.1.0-x86_64.exe')}


def load_prebuilt_packages(prepared,source_head,public_trust,require_clean_source,platform):
    """Keep legacy exact-HEAD checks; admit only the independently pinned historical N."""
    prepared=prepared.resolve();artifacts=(NATIVE/'artifacts').resolve()
    if not prepared.is_relative_to(artifacts):raise RuntimeError('Prebuilt acceptance requires owned artifacts')
    origin=json.loads((prepared/'manifest.json').read_text())
    if origin.get('source_head')!=source_head or origin.get('public_trust')!=public_trust or not origin.get('prepared_only'):
        raise RuntimeError('Actual prepared package source/policy differs')
    qualified=origin.get('kind')=='qualified-update-pair'
    if (require_clean_source or qualified) and origin.get('source_state')!='clean':
        raise RuntimeError('Actual packages must originate from the clean final SHA')
    entries=origin['packages']
    if qualified and (origin.get('schema')!=1 or platform not in {'windows','arch'} or origin.get('platform')!=platform or
                      len(entries)!=2 or {entry['version'] for entry in entries}!={'0.1.0','0.1.1'}):
        raise RuntimeError('Qualified pair requires exactly historical 0.1.0 and current 0.1.1 on the matching platform')
    resolved=[]
    for entry in entries:
        package=(prepared/entry['artifact']).resolve()
        historical_root=HISTORICAL_BASELINE if platform=='windows' else HISTORICAL_ARCH_BASELINE
        if not package.is_relative_to(prepared) and not (qualified and package.is_relative_to(artifacts)) and not (qualified and package.parent==historical_root.resolve()):
            raise RuntimeError('Prepared package leaves its owned namespace')
        if sha(package)!=entry['sha256'] or package.stat().st_size!=entry['bytes']:
            raise RuntimeError('Actual prepared package changed')
        if qualified:
            producer=entry.get('producer',{})
            if entry['version']=='0.1.0' and platform=='windows':
                if (producer.get('kind')!='qualified-historical-installer' or producer.get('source_head')!=HISTORICAL_SOURCE_SHA or
                        Path(producer.get('root','')).resolve()!=HISTORICAL_BASELINE.resolve()):
                    raise RuntimeError('Historical producer identity/root differs')
                qualified_source=qualified_historical_baseline(public_trust)
                if entry['sha256']!=HISTORICAL_PINS['OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip']:
                    raise RuntimeError('Historical pair bytes differ from qualified N')
                origin['validated_historical_producer']=qualified_source
            elif entry['version']=='0.1.0':
                producer_path=(prepared/producer.get('manifest','')).resolve()
                original_root=str(producer.get('root','')).replace('\\','/').rstrip('/').casefold()
                if (producer.get('kind')!='qualified-historical-preparation' or producer.get('source_head')!=HISTORICAL_SOURCE_SHA or
                        original_root!=str(HISTORICAL_ARCH_BASELINE).replace('\\','/').rstrip('/').casefold() or
                        (not producer_path.is_relative_to(artifacts) and producer_path!=HISTORICAL_ARCH_REPORT.resolve()) or
                        producer.get('sha256')!=HISTORICAL_ARCH_REPORT_SHA or sha(producer_path)!=HISTORICAL_ARCH_REPORT_SHA):
                    raise RuntimeError('Historical Arch producer identity/root/receipt differs')
                historical=json.loads(producer_path.read_text())
                if (historical.get('source_head')!=HISTORICAL_SOURCE_SHA or historical.get('source_state')!='clean' or
                        historical.get('platform')!='arch' or historical.get('public_trust')!=public_trust or not historical.get('prepared_only')):
                    raise RuntimeError('Historical Arch source/policy differs')
                originals=[p for p in historical['packages'] if p['version']=='0.1.0']
                if (len(originals)!=1 or originals[0]['sha256']!=HISTORICAL_ARCH_PACKAGE_SHA or
                        entry['sha256']!=HISTORICAL_ARCH_PACKAGE_SHA or entry['bytes']!=originals[0]['bytes']):
                    raise RuntimeError('Historical Arch package is not the independently qualified N')
                origin['validated_historical_producer']={'source_head':HISTORICAL_SOURCE_SHA,'root':str(HISTORICAL_ARCH_BASELINE),
                    'manifest_sha256':HISTORICAL_ARCH_REPORT_SHA,'package_sha256':HISTORICAL_ARCH_PACKAGE_SHA}
            else:
                producer_path=(prepared/producer.get('manifest','')).resolve()
                if producer.get('kind')!='prepared-series' or producer.get('source_head')!=source_head or not producer_path.is_relative_to(artifacts):
                    raise RuntimeError('Current candidate producer differs from owned current source')
                if sha(producer_path)!=producer.get('sha256'):raise RuntimeError('Current candidate producer receipt changed')
                current=json.loads(producer_path.read_text())
                if (current.get('source_head')!=source_head or current.get('source_state')!='clean' or
                        current.get('platform')!=platform or current.get('public_trust')!=public_trust or
                        not current.get('prepared_only') or (platform=='windows' and current.get('unsigned_only') is True) or current.get('kind')=='qualified-update-pair'):
                    raise RuntimeError('Current candidate lacks clean independent signed-package provenance')
                candidates=[p for p in current['packages'] if p['version']==entry['version']]
                if len(candidates)!=1 or candidates[0]['sha256']!=entry['sha256'] or candidates[0]['bytes']!=entry['bytes']:
                    raise RuntimeError('Candidate producer does not identify these exact package bytes')
                produced=(producer_path.parent/candidates[0]['artifact']).resolve()
                if not produced.is_relative_to(artifacts) or sha(produced)!=entry['sha256']:
                    raise RuntimeError('Current producer package changed or leaves owned artifacts')
            if platform=='windows':
                _,version,_=inspect_windows_package(package,public_trust)
                if version!=entry['version']:raise RuntimeError('Qualified pair runtime identity/version differs')
        resolved.append((entry,package))
    return origin,resolved


def verify_rejected_handoff(journal, install, original_hashes):
    # Authenticode is checked after preparing the transaction, before spawning
    # its independent helper. A rejected candidate therefore remains prepared.
    if json.loads(journal.read_text()).get('phase') != 'prepared':
        raise RuntimeError('Rejected signature unexpectedly advanced the transaction')
    if (journal.parent / 'helper-ready.json').exists():
        raise RuntimeError('Rejected signature unexpectedly launched the helper')
    if any(sha(install / name) != digest for name, digest in original_hashes.items()):
        raise RuntimeError('Rejected signature changed an installed executable')


def installer_identity_preserved(observed,original,runtime_version):
    if observed.get('registration_version')!=runtime_version:return False
    comparable=dict(observed);comparable['registration_version']=original['registration_version']
    return comparable==original

def installed_windows_identity(root):
    import winreg
    registry='Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{06A61DE5-408C-46E3-8688-98F6C342A80A}_is1'
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER,registry,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as key:
        location=Path(winreg.QueryValueEx(key,'InstallLocation')[0])
        if location.resolve()!=root.resolve():raise RuntimeError('Installed Apps points outside this owned acceptance installation')
        registration_version=winreg.QueryValueEx(key,'DisplayVersion')[0]
    shortcut=Path(os.environ['APPDATA'])/'Microsoft/Windows/Start Menu/Programs/OrbitChat/OrbitChat.lnk'
    powershell=shutil.which('pwsh')
    script="$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:OC_SHORTCUT);$s.TargetPath"
    target=Path(subprocess.check_output([powershell,'-NoProfile','-NonInteractive','-Command',script],env={**os.environ,'OC_SHORTCUT':str(shortcut)},text=True).strip())
    if not shortcut.is_file() or target.resolve()!=root/'runtime/orbitchat.exe':raise RuntimeError('Installed Start Menu shortcut target differs')
    uninstallers=list((root/'uninstall').glob('unins*.exe'))
    if len(uninstallers)!=1:raise RuntimeError('Unique installed uninstaller missing')
    return {'uninstaller_sha256':sha(uninstallers[0]),'shortcut_sha256':sha(shortcut),'shortcut_target':str(target),
            'registration_version':registration_version}


def installed_windows_clean_namespace():
    import winreg
    registry='Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{06A61DE5-408C-46E3-8688-98F6C342A80A}_is1'
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,registry,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY):
            raise RuntimeError('Existing OrbitChat installer registration must be preserved; /DIR does not isolate AppId')
    except FileNotFoundError:
        pass
    menu=Path(os.environ['APPDATA'])/'Microsoft/Windows/Start Menu/Programs/OrbitChat/OrbitChat.lnk'
    desktop=Path(subprocess.check_output([shutil.which('pwsh'),'-NoProfile','-NonInteractive','-Command',"[Environment]::GetFolderPath('Desktop')"],text=True).strip())/'OrbitChat.lnk'
    if menu.exists() or desktop.exists():raise RuntimeError('Existing OrbitChat installer shortcuts must be preserved')


def wait_windows_installation_idle(root, seconds=30):
    """Wait for the exact installation's whole-file lock, without stopping it."""
    if os.name!='nt':raise RuntimeError('Windows installer lock probe requires Windows')
    lock=Path(root)/'.orbitchat-install.lock'
    started=time.monotonic();deadline=started+seconds
    kernel=ctypes.WinDLL('kernel32',use_last_error=True)
    kernel.CreateFileW.restype=ctypes.c_void_p
    kernel.CreateFileW.argtypes=[ctypes.c_wchar_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_void_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_void_p]
    kernel.CloseHandle.argtypes=[ctypes.c_void_p]
    for name in ['LockFile','UnlockFile']:
        getattr(kernel,name).argtypes=[ctypes.c_void_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_ulong]
    while True:
        if not lock.exists():return round(time.monotonic()-started,3)
        metadata=lock.lstat()
        if lock.is_symlink() or getattr(metadata,'st_file_attributes',0)&0x400 or not lock.is_file():
            raise RuntimeError('Owned installer lock is redirected or not a regular file')
        # OPEN_EXISTING + OPEN_REPARSE_POINT: never create or follow a new lock.
        handle=kernel.CreateFileW(str(lock),0xC0000000,7,None,3,0x00200080,None)
        if handle in (None,ctypes.c_void_p(-1).value):
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            if kernel.LockFile(handle,0,0,0xFFFFFFFF,0xFFFFFFFF):
                kernel.UnlockFile(handle,0,0,0xFFFFFFFF,0xFFFFFFFF)
                return round(time.monotonic()-started,3)
            error=ctypes.get_last_error()
            if error!=33:raise ctypes.WinError(error)
        finally:
            kernel.CloseHandle(handle)
        if time.monotonic()>=deadline:
            raise TimeoutError('Owned temporary uninstaller still holds its installation lock; no next setup started')
        time.sleep(.02)


class Feed(http.server.BaseHTTPRequestHandler):
    objects = {}
    mode = 'valid'
    requests = []

    def log_message(self, *_args):
        pass

    def do_GET(self):
        self.requests.append({'path': self.path, 'mode': self.mode})
        body = self.objects.get(self.path)
        if self.mode == 'feed-down' or body is None:
            self.send_error(503 if self.mode == 'feed-down' else 404)
            return
        self.send_response(200)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        if self.mode == 'incomplete-stage' and self.path.endswith(('.zip', '.zst')):
            self.wfile.write(body[:128])
            self.wfile.flush()
            self.close_connection = True
        else:
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass


def tls_material(root, hostname='localhost'):
    cert, key, ca = root / 'localhost-cert.pem', root / 'localhost-key.pem', root / 'localhost-ca.pem'
    if sys.platform == 'win32':
        # This creates only an ephemeral TLS certificate/PKCS8 PEM, never a PFX.
        script = root / 'tls.ps1'
        script.write_text(r'''$ErrorActionPreference='Stop'
$privateDirectory=Split-Path -Parent $env:OC_TLS_KEY
$acl=Get-Acl -LiteralPath $privateDirectory
$acl.SetAccessRuleProtection($true,$false)
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new([Security.Principal.SecurityIdentifier]::new('S-1-5-18'),'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
Set-Acl -LiteralPath $privateDirectory -AclObject $acl
$issuerRsa=[Security.Cryptography.RSA]::Create(2048)
$issuerRequest=[Security.Cryptography.X509Certificates.CertificateRequest]::new('CN=OrbitChat ephemeral fixture CA',$issuerRsa,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
$issuerRequest.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($true,$false,0,$true))
$issuerRequest.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::KeyCertSign -bor [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::CrlSign,$true))
$issuer=$issuerRequest.CreateSelfSigned([DateTimeOffset]::UtcNow.AddMinutes(-5),[DateTimeOffset]::UtcNow.AddDays(2))
$rsa=[Security.Cryptography.RSA]::Create(2048)
$request=[Security.Cryptography.X509Certificates.CertificateRequest]::new('CN=localhost',$rsa,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
$request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509BasicConstraintsExtension]::new($false,$false,0,$true))
$request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509KeyUsageExtension]::new([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature -bor [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::KeyEncipherment,$true))
$usage=[Security.Cryptography.OidCollection]::new();$usage.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.1'))|Out-Null
$request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($usage,$true))
$san=[Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder]::new();$san.AddDnsName('localhost');$san.AddDnsName($env:OC_TLS_HOST);$san.AddIpAddress([Net.IPAddress]::Loopback);$request.CertificateExtensions.Add($san.Build())
$serial=[Security.Cryptography.RandomNumberGenerator]::GetBytes(20)
$cert=$request.Create($issuer,[DateTimeOffset]::UtcNow.AddMinutes(-5),[DateTimeOffset]::UtcNow.AddDays(1),$serial)
[IO.File]::WriteAllText($env:OC_TLS_CERT,$cert.ExportCertificatePem())
[IO.File]::WriteAllText($env:OC_TLS_CA,$issuer.ExportCertificatePem())
[IO.File]::WriteAllText($env:OC_TLS_KEY,$rsa.ExportPkcs8PrivateKeyPem())
$cert.Dispose();$issuer.Dispose();$rsa.Dispose();$issuerRsa.Dispose()
''', encoding='utf-8')
        subprocess.run(['pwsh', '-NoProfile', '-File', str(script)], check=True,
                       env={**os.environ, 'OC_TLS_CERT': str(cert), 'OC_TLS_KEY': str(key), 'OC_TLS_CA':str(ca), 'OC_TLS_HOST':hostname},
                       stdout=subprocess.DEVNULL)
    else:
        ca_key=root/'ca-private.pem'
        subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2',
                        '-subj', '/CN=OrbitChat ephemeral fixture CA', '-addext', 'basicConstraints=critical,CA:TRUE',
                        '-keyout', str(ca_key), '-out', str(ca)], check=True,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        subprocess.run(['openssl','req','-new','-newkey','rsa:2048','-nodes','-subj','/CN=localhost','-keyout',str(key),'-out',str(root/'server.csr')],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        extensions=root/'server.ext'
        extensions.write_text('basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n')
        subprocess.run(['openssl','x509','-req','-in',str(root/'server.csr'),'-CA',str(ca),'-CAkey',str(ca_key),'-CAcreateserial','-days','1','-extfile',str(extensions),'-out',str(cert)],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        ca_key.chmod(0o600)
        key.chmod(0o600)
    return cert, key, ca


def owned_stop(pid, expected):
    """Terminate only a stable handle to an image belonging to this fixture."""
    if sys.platform == 'win32':
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        kernel.OpenProcess.restype = ctypes.c_void_p
        kernel.OpenProcess.argtypes = [ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
        kernel.QueryFullProcessImageNameW.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_ulong)]
        kernel.TerminateProcess.argtypes = [ctypes.c_void_p, ctypes.c_uint]
        kernel.WaitForSingleObject.argtypes = [ctypes.c_void_p,ctypes.c_ulong]
        kernel.CloseHandle.argtypes = [ctypes.c_void_p]
        handle = kernel.OpenProcess(0x1000 | 0x0001 | 0x100000, False, pid)
        if not handle:
            return
        try:
            if kernel.WaitForSingleObject(handle,0)==0:
                return
            text, size = ctypes.create_unicode_buffer(32768), ctypes.c_ulong(32768)
            if not kernel.QueryFullProcessImageNameW(handle, 0, text, ctypes.byref(size)):
                raise RuntimeError('Cannot verify owned fixture process')
            if Path(text.value).resolve() != expected.resolve():
                raise RuntimeError('Fixture PID image differs; preserved')
            if not kernel.TerminateProcess(handle, 91):
                raise ctypes.WinError(ctypes.get_last_error())
            if kernel.WaitForSingleObject(handle,5000)!=0:
                raise RuntimeError('Owned fixture process did not finish; preserve its temporary directory')
        finally:
            kernel.CloseHandle(handle)
    else:
        import select
        try:
            fd = os.pidfd_open(pid)
        except ProcessLookupError:
            return
        try:
            if select.select([fd],[],[],0)[0]:
                return
            try:
                actual = Path(os.readlink(f'/proc/{pid}/exe'))
            except PermissionError:
                # Default Docker capabilities cannot inspect another UID's
                # proc image. Read it as that OS account without adding caps;
                # the already-open pidfd remains the only signal target.
                import pwd
                account=pwd.getpwuid(os.stat(f'/proc/{pid}').st_uid)
                result=subprocess.run(['/usr/bin/setpriv','--reuid',str(account.pw_uid),
                    '--regid',str(account.pw_gid),'--init-groups','--','/usr/bin/readlink',
                    '--',f'/proc/{pid}/exe'],capture_output=True,text=True,timeout=10,
                    env={'PATH':'/usr/bin:/bin','HOME':account.pw_dir,'USER':account.pw_name,'LOGNAME':account.pw_name})
                if result.returncode:
                    if select.select([fd],[],[],0)[0]:return
                    raise RuntimeError('Cannot verify owned fixture image as its account; preserved')
                if len(result.stdout)>4096:raise RuntimeError('Fixture image path exceeds bound; preserved')
                actual=Path(result.stdout.strip())
            # pacman unlinks the old helper inode while its owned process keeps
            # running. pidfd still binds that exact process; the kernel appends
            # this marker to the original executable path.
            actual_name=str(actual).removesuffix(' (deleted)')
            if Path(actual_name) != expected.resolve():
                raise RuntimeError('Fixture PID image differs; preserved')
            signal.pidfd_send_signal(fd, signal.SIGTERM)
            if not select.select([fd],[],[],10)[0]:
                raise TimeoutError('Owned fixture signal target did not exit; recovery was not started')
        finally:
            os.close(fd)


def wait_owned_helper_exit(pid, seconds=180):
    """Wait only for the acknowledged fixture helper; do not signal it."""
    import select
    try:
        fd=os.pidfd_open(pid)
    except ProcessLookupError:
        return
    try:
        if not select.select([fd],[],[],seconds)[0]:
            raise TimeoutError('Original fixture helper did not exit; its store and package locks were preserved')
    finally:
        os.close(fd)


def wait_for(predicate, seconds=180):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = predicate()
        if result:
            return result
        time.sleep(.05)
    raise TimeoutError('Owned actual update fixture did not settle')


def sanitized_log(path,destination):
    # Only ephemeral synthetic-fixture output is accepted. GLib can otherwise
    # report the operator's installed-app registry while initializing Windows.
    lines=path.read_text(encoding='utf-8',errors='replace').splitlines()
    safe=[]
    for line in lines:
        if 'GLib-GIO-WARNING' in line and ('WindowsApps' in line or 'application manifest' in line):
            safe.append('GLib-GIO warning: host application registry details redacted')
        else:
            safe.append(line)
    destination.write_text('\n'.join(safe)+'\n',encoding='utf-8')


def stop_owned_fixture_children(install,evidence):
    for receipt in evidence.glob('*-booting.json'):
        value=json.loads(receipt.read_text())
        owned_stop(value['pid'],install/'orbitchat.exe')
    for receipt in install.parent.glob('.orbitchat-update-*/helper-ready.json'):
        value=json.loads(receipt.read_text())
        owned_stop(value['pid'],receipt.parent/'orbitchat-update.exe')


def arch_cases(args, private, report, env, cert, packages, envelope, run, manifest, save):
    import pwd
    if subprocess.run(['pacman', '-Q', 'orbitchat-rust'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
        raise RuntimeError('Refuse to replace an existing operator package in the guest')
    if not Path('/usr/lib/polkit-1/polkitd').is_file():
        raise RuntimeError('Owned Arch image lacks actual polkit daemon; no privilege bypass is permitted')
    username = 'orbichat-update-fixture'
    try:
        pwd.getpwnam(username)
        raise RuntimeError('Fixture account already exists; use a fresh owned guest')
    except KeyError:
        pass
    run(['useradd', '--create-home', '--user-group', username])
    user = pwd.getpwnam(username)
    private.chmod(0o755)
    cert.chmod(0o644)
    rule = Path('/etc/polkit-1/rules.d/49-orbichat-actual-fixture.rules')
    if rule.exists():
        raise RuntimeError('Fixture polkit rule already exists; preserved')
    rule.write_text('polkit.addRule(function(action, subject) { if (action.id == "org.freedesktop.policykit.exec" && action.lookup("program") == "/usr/bin/orbitchat-update" && subject.user == "' + username + '") { return polkit.Result.YES; } });\n')
    rule.chmod(0o644)
    Path('/run/dbus').mkdir(exist_ok=True)
    run(['dbus-uuidgen', '--ensure=/etc/machine-id'])
    run(['dbus-daemon', '--system', '--fork', '--nopidfile', '--print-pid'])
    polkit_log = (report / 'guest-polkit.log').open('w')
    polkit = subprocess.Popen(['/usr/lib/polkit-1/polkitd', '--no-debug'], stdout=polkit_log, stderr=subprocess.STDOUT)
    time.sleep(1)
    if polkit.poll() is not None:
        raise RuntimeError('Owned guest polkit daemon exited; inspect guest-polkit.log')
    manifest['guest_authorization'] = {'mechanism': 'actual private system DBus and polkit', 'fixture_user': username,
        'uid': user.pw_uid, 'gid': user.pw_gid, 'rule': 'exact /usr/bin/orbitchat-update only; fixture guest only', 'daemon_pid': polkit.pid}
    previous = packages['0.1.0'].read_bytes()
    candidate = packages['0.1.1'].read_bytes()
    transaction_root = Path('/var/lib/orbitchat-native-updates')
    for case in args.cases.split(','):
        evidence = report / case
        evidence.mkdir()
        root = private / case
        root.mkdir()
        owned_evidence = root / 'evidence'
        owned_evidence.mkdir()
        os.chown(root, user.pw_uid, user.pw_gid)
        root.chmod(0o700)
        os.chown(owned_evidence, user.pw_uid, user.pw_gid)
        run(['pacman', '-U', '--noconfirm', '--noprogressbar', '--', packages['0.1.0']])
        old_app, old_helper = sha(Path('/usr/bin/orbitchat-rust')), sha(Path('/usr/bin/orbitchat-update'))
        run(['runuser', '-u', username, '--', 'pkexec', '/usr/bin/orbitchat-update', '--build-info'])
        data = candidate
        if case == 'helper-failure':
            extracted = private / 'candidate-mutation'
            extracted.mkdir()
            run(['bsdtar', '-xf', packages['0.1.1'], '-C', extracted])
            (extracted / 'usr/bin/orbitchat-update').write_bytes(b'owned invalid native helper')
            modified = private / 'invalid-helper.pkg.tar.zst'
            members = sorted(p.name for p in extracted.iterdir())
            run(['bsdtar', '--zstd', '-cf', modified, '-C', extracted, *members])
            data = modified.read_bytes()
        metadata = envelope('0.1.1', data, 'next.pkg.tar.zst')
        if case == 'bad-hash':
            metadata['payload']['artifacts']['linux-pacman']['sha256'] = '0'*64
            # The caller supplies an anonymous-pipe signing function only.
            metadata['signature'] = envelope.sign(metadata['payload'])
        if case == 'bad-signature':
            metadata['signature'] = base64.b64encode(b'\0'*64).decode()
        Feed.objects=dict(envelope.published)
        artifact_path=urlparse(metadata['payload']['artifacts']['linux-pacman']['url']).path
        Feed.objects[artifact_path]=data
        if case not in ['valid','restart-failure','locked-files','interruption','feed-down','incomplete-stage']:
            Feed.objects['/native/native-update-manifest.json']=json.dumps(metadata).encode()
        if case == 'tampered-artifact':
            Feed.objects[artifact_path] = data[:-1]+bytes([data[-1]^1])
        Feed.mode, Feed.requests = case, []
        config = root / 'fixture.json'
        config.write_text(json.dumps({'root': str(root), 'evidence': str(owned_evidence), 'target_version': '0.1.1',
            'expect_failure': case not in ['valid', 'restart-failure', 'locked-files', 'interruption'],
            'fail_startup_version': '0.1.1' if case == 'restart-failure' else None,
            'startup_delay_ms': 5000 if case == 'interruption' else 0}))
        os.chown(config, user.pw_uid, user.pw_gid)
        runtime_env = {key:value for key,value in env.items() if not key.startswith(('GST_', 'SYSTEM_DEPS_', 'SLINT_', 'ORBITCHAT_'))}
        user_case=Path(user.pw_dir)/'native-update-acceptance'/case
        for directory in [user_case,user_case/'data',user_case/'config',user_case/'cache',user_case/'state',user_case/'runtime']:
            directory.mkdir(parents=True,exist_ok=True);directory.chmod(0o700);os.chown(directory,user.pw_uid,user.pw_gid)
        # Actual application directory selection runs through profile::current;
        # public fixture control/evidence paths do not select its home/profile.
        runtime_env.update(DISABLE_TELEMETRY='1', SSL_CERT_FILE=str(cert), HOME=user.pw_dir,USER=username,LOGNAME=username,
                           XDG_DATA_HOME=str(user_case/'data'),XDG_CONFIG_HOME=str(user_case/'config'),XDG_CACHE_HOME=str(user_case/'cache'),XDG_STATE_HOME=str(user_case/'state'),
                           XDG_RUNTIME_DIR=str(user_case/'runtime'), PATH='/usr/bin:/bin',ORBITCHAT_PROFILE='fixture_named_profile')
        runtime=user_case/'runtime'
        bus=subprocess.check_output(['runuser','-u',username,'--','dbus-daemon','--session','--fork',f'--address=unix:path={runtime / "bus"}','--print-address','--print-pid'],env=runtime_env,text=True).splitlines()
        runtime_env['DBUS_SESSION_BUS_ADDRESS']=bus[0]
        session_bus_pid=int(bus[1])
        old_transactions = set(transaction_root.glob('*/journal.json'))
        lock = Path('/var/lib/pacman/db.lck')
        if case == 'locked-files':
            with lock.open('x') as stream:
                stream.write('owned actual updater fixture lock\n')
        command = ['setpriv', '--reuid', str(user.pw_uid), '--regid', str(user.pw_gid), '--init-groups', '--', '/usr/bin/orbitchat-rust', '--fixture-update', str(config)]
        with (evidence / 'owner.log').open('w') as output:
            owner = subprocess.Popen(command, cwd=root, env=runtime_env, stdout=output, stderr=subprocess.STDOUT)
            # Four UI operations each have a 150-second fixture pump budget:
            # check, download, prepare and controlled restart. Debug package
            # hashing is CPU-bound; the outer watchdog must not kill a healthy
            # owner before those bounded operations finish. Production updater
            # limits and every signature/hash check remain unchanged.
            owner_code = owner.wait(timeout=4 * 150 + 30)
        transactions = list(set(transaction_root.glob('*/journal.json'))-old_transactions)
        checked=owned_evidence/'0.1.0-checked.json'
        if not checked.is_file():raise RuntimeError('Actual user app did not initialize its normal profile/check lifecycle')
        original_profile=json.loads(checked.read_text())['profile_root']
        store_path=Path(original_profile)/'updates'
        recover = case in ['locked-files', 'interruption']
        if case == 'interruption':
            journal = wait_for(lambda: next((p for p in transactions if json.loads(p.read_text()).get('phase') == 'checking'), None))
            wait_for(lambda: (owned_evidence / '0.1.1-booting.json').is_file())
            helper_pid = json.loads((journal.parent / 'helper-ready.json').read_text())['pid']
            owned_stop(helper_pid, Path('/usr/bin/orbitchat-update'))
            child_pid = json.loads((owned_evidence / '0.1.1-booting.json').read_text())['pid']
            owned_stop(child_pid, Path('/usr/bin/orbitchat-rust'))
        elif case == 'locked-files':
            wait_for(lambda: any(json.loads(p.read_text()).get('phase') == 'rolling-back' for p in transactions))
            # RollingBack precedes package-manager work and actual old startup.
            # Keep our own db lock until the original helper exits, releasing
            # its store/transaction locks before a second recovery invocation.
            for journal in transactions:
                helper_pid=json.loads((journal.parent/'helper-ready.json').read_text())['pid']
                wait_owned_helper_exit(helper_pid)
                (evidence/'original-helper-exited.json').write_text(json.dumps({'fixture_only':True,'pid':helper_pid,'observed_process_exit':True,'journal_phase':json.loads(journal.read_text())['phase']}))
            if lock.read_text() != 'owned actual updater fixture lock\n':
                raise RuntimeError('pacman lock ownership changed; preserve it')
            lock.unlink()
        if recover:
            time.sleep(.5)
            for journal in transactions:
                run(['runuser', '-u', username, '--', 'pkexec', '/usr/bin/orbitchat-update', 'recover-arch', store_path, journal.parent.name, 'fixture_named_profile','--fixture-recovered', config], root, runtime_env)
        if transactions:
            wait_for(lambda: all(json.loads(p.read_text()).get('phase') in ['complete', 'rolled-back'] for p in transactions))
            for journal in transactions:
                for name in ['journal.json', 'helper-ready.json', 'failure.json', 'next.json', 'previous.json']:
                    file = journal.parent / name
                    if file.is_file():
                        shutil.copy2(file, evidence / (journal.parent.name+'-'+name))
                context_file=journal.parent/'restart-context.json'
                if context_file.is_file():
                    context=json.loads(context_file.read_text())
                    context_summary={'schema':1,'fixture_only':True,'uid':context['uid'],'gid':context['gid'],'home_matches_account':context['home']==user.pw_dir,
                                     'profile_directory_matches_app':context['profile_directory']==original_profile,'environment_keys':sorted(context['environment']),
                                     'serialized_sha256':sha(context_file),'mode':oct(context_file.stat().st_mode&0o777),'owner_uid':context_file.stat().st_uid}
                    if not context_summary['home_matches_account'] or not context_summary['profile_directory_matches_app'] or context_summary['mode']!='0o600' or context_summary['owner_uid']!=0:
                        raise RuntimeError('Authenticated restart context was not privately preserved')
                    (evidence/'restart-context-summary.json').write_text(json.dumps(context_summary,indent=2))
        version = subprocess.check_output(['pacman', '-Q', 'orbitchat-rust'], text=True).split()[1].rsplit('-',1)[0]
        expected = '0.1.1' if case == 'valid' else '0.1.0'
        if owner_code or version != expected:
            raise RuntimeError(f'{case}: owner exit={owner_code}, actual pacman version={version}, expected exit0/{expected}')
        if case == 'valid':
            wait_for(lambda: (owned_evidence / '0.1.1-exited.json').is_file())
            if not (owned_evidence / '0.1.1-ready.json').is_file():
                raise RuntimeError('Actual unprivileged app did not acknowledge startup')
            before=json.loads((owned_evidence/'0.1.0-checked.json').read_text())
            after=json.loads((owned_evidence/'0.1.1-ready.json').read_text())
            if before['user_profile']!='fixture_named_profile' or before['profile_root']!=after['profile_root']:
                raise RuntimeError('Actual named profile was not preserved through pkexec and restart')
            if not Path(after['profile_root']).is_relative_to(Path(user.pw_dir)):
                raise RuntimeError('Actual restarted app bypassed its normal user home directory')
        if case in ['restart-failure', 'locked-files', 'interruption']:
            time.sleep(3.5)
        for file in owned_evidence.glob('*.json'):
            shutil.copy2(file, evidence / file.name)
        if version == '0.1.0' and (sha(Path('/usr/bin/orbitchat-rust')) != old_app or sha(Path('/usr/bin/orbitchat-update')) != old_helper):
            raise RuntimeError('Rollback changed the verified previous app/helper bytes')
        manifest['cases'].append({'case': case, 'owner_command': command, 'owner_exit_code': owner_code, 'owner_pid': owner.pid,
            'fixture_uid': user.pw_uid, 'installed_version': version, 'app_sha256': sha(Path('/usr/bin/orbitchat-rust')),
            'helper_sha256': sha(Path('/usr/bin/orbitchat-update')), 'transactions': len(transactions), 'requests': Feed.requests, 'exit_code':0})
        save()
        owned_stop(session_bus_pid,Path('/usr/bin/dbus-daemon'))
    run(['pacman', '-R', '--noconfirm', '--', 'orbitchat-rust'])
    polkit.terminate()
    polkit.wait(timeout=10)
    polkit_log.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('platform', choices=['windows', 'arch'])
    parser.add_argument('--series', required=True)
    parser.add_argument('--profile', choices=['debug', 'release'], default='debug')
    parser.add_argument('--require-clean-source',action='store_true')
    parser.add_argument('--cases', default='valid,tampered-artifact,bad-hash,bad-signature,feed-down,incomplete-stage,helper-failure,restart-failure,locked-files,interruption')
    parser.add_argument('--wrong-cert-thumbprint',help='Owned temporary trusted negative certificate, never the real release pin')
    parser.add_argument('--private-policy',type=Path,help='Reviewed public private-self-signed trust; no fixture key')
    parser.add_argument('--prepare-only',action='store_true',help='Build/package versions with no metadata key in memory')
    parser.add_argument('--prepare-current-only',action='store_true',help='With --prepare-only, package the unchanged current version; no Windows signer or synthesized N/N+1')
    parser.add_argument('--synthetic-pair',action='store_true',help='Fixture-only protocol regression: build isolated 0.1.0/0.1.1 from current source; never qualifies historical/public binaries')
    parser.add_argument('--installer-feed-isolation',action='store_true',help='Owned private HTTPS loopback443 with the reviewed Ghostdrive hostname; no server/host DNS changes')
    parser.add_argument('--installed-setup',type=Path,help='Signed Setup N used to bootstrap each Windows acceptance root instead of ZIP extraction')
    parser.add_argument('--prebuilt-series',help='Prior genuine prepare-only report under artifacts')
    parser.add_argument('--companion-series',help='Other platform genuine packages, required for private metadata')
    parser.add_argument('--private-key-stdin',action='store_true',help='Private metadata key over anonymous stdin only, after prebuilt package preparation')
    parser.add_argument('--published-series',help='Host-published canonical metadata/objects; required by private Arch acceptance')
    args = parser.parse_args()
    validate_synthetic_pair(args)
    private_mode=args.private_policy is not None
    if args.prepare_current_only and not args.prepare_only:raise RuntimeError('--prepare-current-only requires --prepare-only')
    if args.prepare_only and args.prebuilt_series:raise RuntimeError('Prepare and prebuilt acceptance are separate')
    if args.private_key_stdin and not args.prebuilt_series:raise RuntimeError('Real private key may only enter prebuilt acceptance; never build with credentials')
    if private_mode and not args.prepare_only and not args.prebuilt_series:raise RuntimeError('Private acceptance first requires credential-free genuine package preparation')
    if os.environ.get('GITHUB_ACTIONS') == 'true':
        raise RuntimeError('Actual local acceptance does not dispatch hosted jobs')
    if (args.platform == 'windows') != (sys.platform == 'win32'):
        raise RuntimeError('Run the matching native platform')
    if args.installed_setup:
        if args.platform!='windows' or not private_mode or not args.prebuilt_series or not args.installer_feed_isolation:
            raise RuntimeError('Installed acceptance requires prepared signed Windows packages and explicit private isolated transport')
        installed_windows_clean_namespace()
    if args.platform == 'arch' and (not Path('/.dockerenv').is_file() or os.environ.get('ORBITCHAT_ISOLATED_UPDATER') != '1'):
        raise RuntimeError('Arch acceptance requires a fresh explicitly owned Docker guest')
    report = (NATIVE / 'artifacts' / args.series).resolve()
    if not report.is_relative_to((NATIVE / 'artifacts').resolve()):
        raise RuntimeError('Evidence must remain under native/artifacts')
    report.mkdir(parents=True, exist_ok=False)
    if args.platform=='arch':
        # Windows worktree gitdir paths are unusable in Linux. The local host
        # wrapper derives these from real git exits and rechecks after the guest.
        source_head=os.environ.get('ORBITCHAT_SOURCE_SHA','')
        clean=os.environ.get('ORBITCHAT_SOURCE_CLEAN','')
        if not re.fullmatch(r'[0-9a-f]{40}',source_head) or clean not in ('0','1'):
            raise RuntimeError('Run the host wrapper with actual Git source provenance')
        source_status='' if clean=='1' else 'host-dirty'
    else:
        source_head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=REPOSITORY,text=True).strip()
        source_status=subprocess.check_output(['git','status','--porcelain'],cwd=REPOSITORY,text=True).strip()
    if args.require_clean_source and source_status:
        raise RuntimeError('Final actual updater acceptance requires a clean committed source tree')
    manifest = {'source': 'local-process', 'source_head':source_head,'source_state':'dirty' if source_status else 'clean', 'platform': args.platform, 'fixture_trust': not private_mode, 'private_self_signed':private_mode,
                'production_signature': False, 'profile': args.profile, 'synthetic_pair': args.synthetic_pair, 'checks': [], 'cases': []}
    if args.synthetic_pair:
        manifest['qualification']='synthetic-protocol-regression'
        manifest['historical_public_binaries_qualified']=False
    manifest['source_provenance']='host-git-wrapper' if args.platform=='arch' else 'native-git'
    manifest_path = report / 'manifest.json'

    def save():
        manifest_path.write_text(json.dumps(manifest, indent=2), encoding='utf-8')

    def run(command, cwd=NATIVE, env=None, allow_failure=False,input_bytes=None):
        number = len(manifest['checks']) + 1
        log = report / f'{number:02d}.log'
        started = time.monotonic()
        print('RUN', ' '.join(map(str, command)), flush=True)
        with log.open('w', encoding='utf-8') as output:
            result = subprocess.run(list(map(str, command)), cwd=cwd, env=env,input=input_bytes,
                                    stdout=output, stderr=subprocess.STDOUT)
        manifest['checks'].append({'command': list(map(str, command)), 'cwd': str(cwd),
                                  'exit_code': result.returncode, 'seconds': round(time.monotonic()-started, 3), 'log': log.name})
        save()
        sanitized_log(log,log)
        if result.returncode and not allow_failure:
            raise RuntimeError(f'Actual child failed ({result.returncode}); see {log.name}')
        return result

    with tempfile.TemporaryDirectory(prefix='orbitchat-actual-update-') as temporary:
        private = Path(temporary).resolve()
        if private.is_relative_to(REPOSITORY.resolve()):
            raise RuntimeError('TLS secrets must remain outside the repository')
        public_config=json.loads(args.private_policy.read_text()) if private_mode else None
        if private_mode and (public_config.get('profile')!='private-self-signed' or len(public_config.get('keys',{}))!=1):raise RuntimeError('Explicit private release public policy required')
        key_id=next(iter(public_config['keys'])) if private_mode else 'fixture-key'
        keys={'public':public_config['keys'][key_id],'private':None} if private_mode else json.loads(subprocess.check_output(['node', '-e', KEYGEN], text=True))
        isolated_ghost=bool(args.installer_feed_isolation)
        if isolated_ghost and (not private_mode or public_config['source']!='https://ghostdrive.zapto.org/native/' or (args.platform!='windows' and not args.prepare_only)):
            raise RuntimeError('Installer isolation requires exact private Ghostdrive policy and Windows acceptance (Arch package preparation only)')
        cert, key, ca = tls_material(private,'ghostdrive.zapto.org' if isolated_ghost else 'localhost')
        requested_port=(0 if args.prepare_only else 48443) if isolated_ghost else (urlparse(public_config['source']).port if private_mode else 0)
        if private_mode and not isolated_ghost and (urlparse(public_config['source']).hostname!='localhost' or not requested_port):raise RuntimeError('Controlled local acceptance requires the reviewed localhost HTTPS port')
        server = http.server.ThreadingHTTPServer(('127.0.0.1', requested_port), Feed)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        server.socket = context.wrap_socket(server.socket, server_side=True)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        source = public_config['source'] if isolated_ghost else f'https://localhost:{server.server_port}/native/'
        trust = private / 'public-trust.json'
        trust.write_text(json.dumps(public_config if private_mode else {'profile': 'fixture', 'source': source, 'keys': {'fixture-key': keys['public']}}), encoding='utf-8')
        manifest['public_trust'] = json.loads(trust.read_text())
        env = {**os.environ, 'DISABLE_TELEMETRY': '1', 'CARGO_INCREMENTAL': '0',
               'CARGO_PROFILE_DEV_DEBUG': '0', 'CARGO_PROFILE_TEST_DEBUG': '0', 'CARGO_BUILD_JOBS': os.environ.get('CARGO_BUILD_JOBS','1'),
               'ORBITCHAT_UPDATE_TRUST_FILE': str(trust), 'SSL_CERT_FILE': str(ca)}
        if args.prepare_current_only:
            env={name:value for name,value in env.items() if not name.startswith('SIGNING_') and
                 name not in {'ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64','ORBITCHAT_PRIVATE_KEY_PROVIDER'}}
        if sys.platform == 'win32':
            env['ORBITCHAT_GSTREAMER_SDK'] = os.environ.get('ORBITCHAT_GSTREAMER_SDK',str(REPOSITORY / '.tmp/native-deps/gstreamer'))
            env['PATH'] = str(Path(env['ORBITCHAT_GSTREAMER_SDK']) / 'bin') + os.pathsep + env['PATH']
        env.setdefault('CARGO_TARGET_DIR', str(NATIVE / 'target'))
        packages = {}
        if args.prebuilt_series:
            prepared=(NATIVE/'artifacts'/args.prebuilt_series).resolve()
            origin,verified_packages=load_prebuilt_packages(prepared,source_head,manifest['public_trust'],args.require_clean_source,args.platform)
            if args.installed_setup and origin.get('kind')=='qualified-update-pair' and sha(args.installed_setup.resolve())!=origin['validated_historical_producer']['pins']['OrbitChat-Setup-0.1.0-x86_64.exe']:
                raise RuntimeError('Installed pair must bootstrap the exact qualified historical Setup')
            manifest['prepared_provenance']=origin
            for package,source_package in verified_packages:
                destination=report/source_package.name;shutil.copy2(source_package,destination);packages[package['version']]=destination
        else:
            baseline=private/'frozen-source'
            baseline_native=baseline/'client/native'
            shutil.copytree(NATIVE,baseline_native,ignore=shutil.ignore_patterns('target','artifacts','__pycache__','.superpowers'))
            shutil.copy2(REPOSITORY/'LICENSE',baseline/'LICENSE')
            (baseline/'contracts').mkdir()
            shutil.copy2(REPOSITORY/'contracts/permissions.json',baseline/'contracts/permissions.json')
            manifest['frozen_source_inventory']={p.relative_to(baseline).as_posix():sha(p) for p in sorted(baseline.rglob('*')) if p.is_file()}
            current_version=re.search(r'(?m)^version = "([^"]+)"$',(baseline_native/'Cargo.toml').read_text()).group(1)
            manifest['source_version']=current_version
            save()
            for version in preparation_versions(current_version,args.prepare_current_only,args.synthetic_pair):
                snapshot = private / ('source-' + version)
                native = snapshot / 'client/native'
                shutil.copytree(baseline_native,native)
                shutil.copy2(baseline / 'LICENSE', snapshot / 'LICENSE')
                (snapshot / 'contracts').mkdir()
                shutil.copy2(baseline / 'contracts/permissions.json', snapshot / 'contracts/permissions.json')
                lock = native / 'Cargo.lock'
                if not args.prepare_current_only:
                    rewrite_pair_versions(native,version,current_version,args.synthetic_pair)
                command = ['cargo', 'build', '--workspace', '--locked'] + (['--release'] if args.profile == 'release' else [])
                if sys.platform == 'win32':
                    command = ['pwsh', '-NoProfile', '-Command', "& ./scripts/native-cargo.ps1 -CargoArguments @('build','--workspace','--locked'" + (",'--release'" if args.profile == 'release' else '') + ')']
                run(command, native, env)
                run([sys.executable, 'scripts/package.py', args.platform, '--profile', args.profile,
                     '--output', str(native / 'artifacts/e2e-package')], native, env)
                produced = [p for p in (native / 'artifacts/e2e-package').iterdir() if p.name.endswith(('.zip', '.pkg.tar.zst'))]
                if len(produced) != 1:
                    raise RuntimeError('Expected one complete genuine native package')
                destination = report / produced[0].name
                if private_mode and args.platform=='windows' and not (args.prepare_only and args.prepare_current_only):
                    signature_dir=private/('signing-'+version);signature_dir.mkdir()
                    with zipfile.ZipFile(produced[0]) as unsigned:
                        for name in ['orbitchat.exe','orbitchat-update.exe']:(signature_dir/name).write_bytes(unsigned.read(name))
                    sign_env={k:v for k,v in env.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']}
                    sign_env['SIGNING_CERTIFICATE_THUMBPRINT']=public_config['windowsPublisher']['thumbprints'][0]
                    run(['pwsh','-NoProfile','-NonInteractive','-File',NATIVE/'scripts/windows-authenticode-sign.ps1','-InputDirectory',signature_dir,'-PublicTrust',trust,'-Output',private/('signature-'+version+'.json')],env=sign_env)
                    version_output=report/('signed-'+version);version_output.mkdir()
                    repacked=version_output/destination.name
                    run([sys.executable,NATIVE/'scripts/repack-signed-windows.py','--unsigned',produced[0],'--signed',signature_dir,'--output',repacked],env=env)
                    shutil.copy2(repacked,destination)
                    manifest.setdefault('authenticode',[]).append(json.loads((private/('signature-'+version+'.json')).read_text()))
                else:shutil.copy2(produced[0], destination)
                packages[version] = destination
                manifest.setdefault('packages', []).append({'version': version, 'artifact': destination.name,
                    'sha256': sha(destination), 'bytes': destination.stat().st_size,
                    'source_cargo_sha256': sha(native / 'Cargo.toml'), 'source_lock_sha256': sha(lock),
                    'source_inventory': {p.relative_to(native).as_posix():sha(p) for p in sorted(native.rglob('*'))
                        if p.is_file() and p.suffix in {'.rs','.slint','.toml'} and not p.is_relative_to(native/'artifacts')}})
                save()

        release_tool=Path(env['CARGO_TARGET_DIR'])/args.profile/('orbitchat-release.exe' if sys.platform=='win32' else 'orbitchat-release')
        if args.prepare_only:
            manifest['prepared_only']=True
            if args.prepare_current_only and args.platform=='windows':manifest['unsigned_only']=True
            save();server.shutdown();server.server_close()
            print('PASS: synthetic fixture pair prepared; historical/public binary qualification NOT RUN' if args.synthetic_pair else 'PASS: genuine private release packages prepared without metadata credentials',flush=True)
            return 0
        if private_mode:
            if args.private_key_stdin:keys['private']=sys.stdin.buffer.read(4097).decode().strip()
            elif args.platform=='windows':
                provider=os.environ.get('ORBITCHAT_PRIVATE_KEY_PROVIDER')
                if not provider:raise RuntimeError('Real private metadata provider required')
                key_env={k:v for k,v in env.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']}
                keys['private']=subprocess.check_output(['pwsh','-NoProfile','-NonInteractive','-File',str(NATIVE/'scripts/private-release-material.ps1'),'-Action','emit-key','-Directory',provider],env=key_env,text=True).strip()
            else:raise RuntimeError('Real private metadata key requires anonymous stdin after prebuilt preparation')
            if not keys['private'] or len(keys['private'])>4096:raise RuntimeError('Invalid private metadata provider output')
        feed=private/'published/native';feed.parent.mkdir()
        canonical_manifests={}
        published_input=(NATIVE/'artifacts'/args.published_series).resolve() if args.published_series else None
        if published_input and not published_input.is_relative_to((NATIVE/'artifacts').resolve()):raise RuntimeError('Published acceptance input must be owned artifacts')
        companion=(NATIVE/'artifacts'/args.companion_series).resolve() if args.companion_series else None
        if companion:
            if not companion.is_relative_to((NATIVE/'artifacts').resolve()):raise RuntimeError('Companion packages must be owned artifacts')
            companion_origin,companion_packages=load_prebuilt_packages(companion,source_head,manifest['public_trust'],args.require_clean_source,
                'arch' if args.platform=='windows' else 'windows')
            manifest['companion_provenance']=companion_origin
        if private_mode and args.platform=='windows' and not companion:raise RuntimeError('Private publication requires both actual platforms')
        for version in ['0.1.0','0.1.1']:
            signed=report/f'{version}-canonical-signed.json'
            if published_input:
                signed_source=published_input/'published-feed/releases'/version/'native-update-manifest.json'
                canonical_manifests[version]=json.loads(signed_source.read_text());continue
            package_args=['--windows' if args.platform=='windows' else '--arch',packages[version]]
            if companion:
                entry,other=next((p,path) for p,path in companion_packages if p['version']==version)
                if sha(other)!=entry['sha256']:raise RuntimeError('Companion package changed')
                package_args+=['--arch' if args.platform=='windows' else '--windows',other]
            run([release_tool,'manifest','--config',trust,*package_args,'--version',version,'--minimum','0.1.0','--key-id',key_id,'--key-source','stdin','--output',signed],env=env,input_bytes=keys['private'].encode())
            previous_pointer=sha(feed/'native-update-manifest.json') if version=='0.1.1' else None
            run([release_tool,'publish','--config',trust,*package_args,'--manifest',signed,'--feed-dir',feed]+(['--expected-current-sha256',previous_pointer] if previous_pointer else []),env=env)
            canonical_manifests[version]=json.loads(signed.read_text())
        if published_input:shutil.copytree(published_input/'published-feed',feed)
        if private_mode and args.platform=='windows':shutil.copytree(feed,report/'published-feed')
        published={'/native/'+p.relative_to(feed).as_posix():p.read_bytes() for p in feed.rglob('*')
                   if p.is_file() and p.name.endswith(('.json','.zip','.pkg.tar.zst'))}
        negative_count=0
        def sign_payload(payload):
            nonlocal negative_count
            negative_count+=1
            path=private/f'adversarial-payload-{negative_count}.json';path.write_text(json.dumps(payload))
            signed=report/f'adversarial-signed-{negative_count}.json'
            if private_mode:
                # Controlled adversarial data signing only; normal publication never signs unchecked inputs.
                script="const c=require('node:crypto');let s='';process.stdin.on('data',x=>s+=x);process.stdin.on('end',()=>{const v=JSON.parse(s);const k=c.createPrivateKey({key:Buffer.from(v.key,'base64'),format:'der',type:'pkcs8'});process.stdout.write(c.sign(null,Buffer.from(v.canonical,'utf8'),k).toString('base64'));});"
                anonymous=json.dumps({'key':keys['private'],'canonical':json.dumps(payload,sort_keys=True,separators=(',',':'),ensure_ascii=False)}).encode()
                signature=subprocess.check_output(['node','-e',script],input=anonymous).decode();anonymous=None
                signed.write_text(json.dumps({'signature':signature,'payload':payload,'test_only':True}),encoding='utf-8')
                return signature
            run([release_tool,'sign-fixture','--config',trust,'--payload',path,'--key-id',key_id,'--key-source','stdin','--output',signed],env=env,input_bytes=keys['private'].encode())
            return json.loads(signed.read_text())['signature']
        def envelope(version,data,_name):
            value=json.loads(json.dumps(canonical_manifests[version]))
            kind='windows-zip' if args.platform=='windows' else 'linux-pacman'
            artifact=value['payload']['artifacts'][kind]
            if len(data)!=artifact['size'] or hashlib.sha256(data).hexdigest()!=artifact['sha256']:
                artifact.update(size=len(data),sha256=hashlib.sha256(data).hexdigest(),sha512=base64.b64encode(hashlib.sha512(data).digest()).decode())
                value['signature']=sign_payload(value['payload'])
            return value
        envelope.sign = sign_payload
        envelope.published=published

        if args.platform == 'arch':
            arch_cases(args,private,report,env,ca,packages,envelope,run,manifest,save)
            server.shutdown();server.server_close()
            print('PASS: actual native private signed app/helper and Ed25519 lifecycle; no public-production claim' if private_mode else 'PASS: actual native Arch fixture app/helper, pacman, private polkit lifecycle; production signing NOT RUN')
            return 0
        original = packages['0.1.0'].read_bytes()
        candidate = packages['0.1.1'].read_bytes()
        for case in args.cases.split(','):
            evidence = report / case
            evidence.mkdir()
            case_root = private / case
            if args.installed_setup:
                if args.platform!='windows' or not private_mode:
                    raise RuntimeError('Installed acceptance requires the real Windows private Setup')
                installer_root=case_root/'installed'
                installed_windows_clean_namespace()
                case_root.mkdir(parents=True)
                run([args.installed_setup.resolve(),'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/TASKS=',f'/DIR={installer_root}'],case_root,env)
                install=installer_root/'runtime'
                if json.loads((install/'native-install.json').read_text())['version']!='0.1.0':
                    raise RuntimeError('Setup did not install the genuine N runtime')
                installer_identity=installed_windows_identity(installer_root)
                profile_root=case_root/'profiles/default'/hashlib.sha256(b'http://127.0.0.1:9/api/v1/').hexdigest()
                profile_root.mkdir(parents=True,exist_ok=True)
                profile_sentinel=profile_root/'owned-installer-preservation.txt'
                profile_sentinel.write_text('Owned profile retained through updater and uninstall')
            else:
                install = case_root / 'app'
                install.mkdir(parents=True)
                with zipfile.ZipFile(io.BytesIO(original)) as archive:
                    archive.extractall(install)
            original_hashes = {name: sha(install / name) for name in ['orbitchat.exe', 'orbitchat-update.exe']}
            data = candidate
            if case == 'helper-failure':
                with zipfile.ZipFile(io.BytesIO(candidate)) as archive:
                    files = {name: archive.read(name) for name in archive.namelist()}
                files['orbitchat-update.exe'] = b'owned deliberately invalid native helper'
                marker = json.loads(files['native-install.json'])
                for entry in marker['files']:
                    if entry['path'] == 'orbitchat-update.exe':
                        entry.update(size=len(files['orbitchat-update.exe']), sha256=hashlib.sha256(files['orbitchat-update.exe']).hexdigest())
                files['native-install.json'] = json.dumps(marker).encode()
                stream = io.BytesIO()
                with zipfile.ZipFile(stream, 'w', zipfile.ZIP_DEFLATED) as archive:
                    for name, contents in files.items():
                        archive.writestr(name, contents)
                data = stream.getvalue()
            if private_mode and case in ['unsigned-package','wrong-certificate','tampered-executable']:
                with zipfile.ZipFile(io.BytesIO(candidate)) as archive:files={name:archive.read(name) for name in archive.namelist()}
                if case in ['unsigned-package','wrong-certificate']:
                    mutation=case_root/'unsigned-mutation';mutation.mkdir()
                    tools=sorted((Path(os.environ['ProgramFiles(x86)'])/'Windows Kits/10/bin').glob('*/x64/signtool.exe'))
                    if not tools:raise RuntimeError('Microsoft SignTool required for actual signature removal')
                    if case=='wrong-certificate' and not args.wrong_cert_thumbprint:
                        # Existing OS-trusted Microsoft SDK PE proves exact
                        # publisher/pin rejection without creating/importing keys.
                        for name in ['orbitchat.exe','orbitchat-update.exe']:files[name]=tools[-1].read_bytes()
                    else:
                        for name in ['orbitchat.exe','orbitchat-update.exe']:
                            executable=mutation/name;executable.write_bytes(files[name]);run([tools[-1],'remove','/s',executable],case_root,env);files[name]=executable.read_bytes()
                    if case=='wrong-certificate' and args.wrong_cert_thumbprint:
                        wrong_policy=json.loads(json.dumps(public_config));wrong_policy['windowsPublisher']['thumbprints']=[args.wrong_cert_thumbprint]
                        wrong_path=mutation/'wrong-public-policy.json';wrong_path.write_text(json.dumps(wrong_policy))
                        signer_env={k:v for k,v in env.items() if k not in ['SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']};signer_env['SIGNING_CERTIFICATE_THUMBPRINT']=args.wrong_cert_thumbprint
                        run(['pwsh','-NoProfile','-NonInteractive','-File',NATIVE/'scripts/windows-authenticode-sign.ps1','-InputDirectory',mutation,'-PublicTrust',wrong_path,'-Output',mutation/'wrong-signature.json'],case_root,signer_env)
                        for name in ['orbitchat.exe','orbitchat-update.exe']:files[name]=(mutation/name).read_bytes()
                else:
                    changed=bytearray(files['orbitchat.exe']);changed[128]^=1;files['orbitchat.exe']=bytes(changed)
                marker=json.loads(files['native-install.json'])
                for entry in marker['files']:
                    if entry['path'] in ['orbitchat.exe','orbitchat-update.exe']:entry.update(size=len(files[entry['path']]),sha256=hashlib.sha256(files[entry['path']]).hexdigest())
                files['native-install.json']=json.dumps(marker).encode();stream=io.BytesIO()
                with zipfile.ZipFile(stream,'w',zipfile.ZIP_DEFLATED) as archive:
                    for name,contents in files.items():archive.writestr(name,contents)
                data=stream.getvalue()
            metadata = envelope('0.1.1', data, 'next.zip')
            if case == 'bad-hash':
                payload = metadata['payload']
                payload['artifacts']['windows-zip']['sha256'] = '0' * 64
                metadata['signature'] = sign_payload(payload)
            if private_mode and case=='wrong-metadata-key':metadata['keyId']='untrusted-private-key'
            if private_mode and case=='stale-manifest':
                import datetime
                metadata['payload']['publishedAt']=(datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(days=3)).isoformat().replace('+00:00','Z')
                metadata['payload']['expiresAt']=(datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(days=2)).isoformat().replace('+00:00','Z')
                metadata['signature']=sign_payload(metadata['payload'])
            if private_mode and case=='replayed-manifest':metadata=json.loads(json.dumps(canonical_manifests['0.1.0']))
            if case == 'bad-signature':
                metadata['signature'] = base64.b64encode(b'\0' * 64).decode()
            Feed.objects=dict(published)
            artifact_path=urlparse(metadata['payload']['artifacts']['windows-zip']['url']).path
            Feed.objects[artifact_path]=data
            if case not in ['valid','restart-failure','locked-files','interruption','feed-down','incomplete-stage']:
                Feed.objects['/native/native-update-manifest.json']=json.dumps(metadata).encode()
            if case == 'tampered-artifact':
                Feed.objects[artifact_path] = data[:-1] + bytes([data[-1] ^ 1])
            Feed.mode, Feed.requests = case, []
            config = case_root / 'fixture.json'
            config.write_text(json.dumps({'root': str(case_root), 'evidence': str(evidence), 'target_version': '0.1.1',
                'expect_failure': case not in ['valid', 'restart-failure', 'locked-files', 'interruption'],
                'fail_startup_version': '0.1.1' if case == 'restart-failure' else None,
                'startup_delay_ms': 5000 if case == 'interruption' else 0,
                'isolated_installer_feed':isolated_ghost}), encoding='utf-8')
            runtime_env = {k: v for k, v in env.items() if not k.startswith(('GST_', 'SYSTEM_DEPS_', 'SLINT_', 'ORBITCHAT_'))}
            runtime_env.update(DISABLE_TELEMETRY='1', SSL_CERT_FILE=str(ca),
                               PATH=str(install)+os.pathsep+str(Path(os.environ['SystemRoot']) / 'System32'), GST_REGISTRY=str(case_root / 'gst-registry.bin'))
            locked = None
            if case == 'locked-files':
                kernel = ctypes.WinDLL('kernel32', use_last_error=True)
                kernel.CreateFileW.restype = ctypes.c_void_p
                kernel.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_void_p]
                locked = kernel.CreateFileW(str(install / 'orbitchat.exe'), 0x80000000, 3, None, 3, 0, None)
                if locked in (None, ctypes.c_void_p(-1).value):
                    raise ctypes.WinError(ctypes.get_last_error())
            raw_log=case_root/'owner-raw.log'
            with raw_log.open('w') as output:
                owner = subprocess.Popen([str(install / 'orbitchat.exe'), '--fixture-update', str(config)], cwd=install,
                                         env=runtime_env, stdout=output, stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
                try:
                    owner_code = owner.wait(timeout=4 * 150 + 30)
                except subprocess.TimeoutExpired:
                    stop_owned_fixture_children(install,evidence)
                    owner.kill();owner_code=owner.wait(timeout=10)
                    manifest['cases'].append({'case':case,'owner_pid':owner.pid,'owner_exit_code':owner_code,'exit_code':1,'reason':'actual owner timed out; only owned fixture processes were stopped'})
                    save()
                    output.flush();sanitized_log(raw_log,evidence/'owner.log')
                    owner._handle.Close()
                    raise
                # Windows retains the exited image while its owned process
                # handle remains open. Close only our Popen handle before cleanup.
                owner._handle.Close()
            sanitized_log(raw_log,evidence/'owner.log')
            transactions = list(install.parent.glob('.orbitchat-update-*/journal.json'))
            if private_mode and case in ['unsigned-package', 'wrong-certificate', 'tampered-executable'] and len(transactions) != 1:
                raise RuntimeError('Signature rejection must reach exactly one prepared handoff')
            if case == 'interruption':
                journal_path = wait_for(lambda: next((p for p in transactions if json.loads(p.read_text()).get('phase') == 'starting'), None))
                transaction = journal_path.parent
                boot = wait_for(lambda: (evidence / '0.1.1-booting.json').exists())
                del boot
                helper_pid = json.loads((transaction / 'helper-ready.json').read_text())['pid']
                owned_stop(helper_pid, transaction / 'orbitchat-update.exe')
                child_pid = json.loads((evidence / '0.1.1-booting.json').read_text())['pid']
                owned_stop(child_pid, install / 'orbitchat.exe')
                time.sleep(.5)
                run([install / 'orbitchat.exe', '--fixture-recovered', config],case_root,runtime_env)
                time.sleep(3.5)
            elif case == 'locked-files':
                # Keep the own no-share-delete handle until the actual helper
                # records rollback. Releasing after a timer races its health
                # checks; opening a second helper then only tests contention.
                wait_for(lambda: any(json.loads(p.read_text()).get('phase')=='rolled-back' for p in transactions),180)
                ctypes.WinDLL('kernel32').CloseHandle.argtypes = [ctypes.c_void_p]
                ctypes.WinDLL('kernel32').CloseHandle(locked)
                wait_for(lambda: (evidence/'0.1.0-exited.json').is_file() and json.loads((evidence/'0.1.0-exited.json').read_text())['pid']!=owner.pid)
                time.sleep(.5)
            if transactions:
                if case == 'helper-failure':
                    run([install / 'orbitchat-update.exe', 'recover-windows-auto', case_root / 'updates', install], case_root, runtime_env)
                if private_mode and case in ['unsigned-package', 'wrong-certificate', 'tampered-executable']:
                    for journal_path in transactions:
                        verify_rejected_handoff(journal_path, install, original_hashes)
                    if not any(request['path'] == artifact_path for request in Feed.requests):
                        raise RuntimeError('Signature rejection did not exercise the candidate download')
                else:
                    wait_for(lambda: all(json.loads(p.read_text()).get('phase') in ['complete', 'rolled-back'] for p in transactions), 180)
                for journal_path in transactions:
                    for name in ['journal.json', 'helper-ready.json', 'startup-ready.json', 'startup-exit.json', 'failure.json', 'manifest.json']:
                        path = journal_path.parent / name
                        if path.exists():
                            shutil.copy2(path, evidence / (journal_path.parent.name + '-' + name))
            version = json.loads((install / 'native-install.json').read_text())['version']
            expected = '0.1.1' if case == 'valid' else '0.1.0'
            if owner_code != 0 or version != expected:
                raise RuntimeError(f'{case}: owner exit={owner_code}, installed version={version}; expected exit0/{expected}')
            if case == 'valid':
                wait_for(lambda: (evidence / '0.1.1-exited.json').is_file())
                if not (evidence / '0.1.1-ready.json').is_file():
                    raise RuntimeError('Complete update lacks actual Slint/profile readiness')
                if not any(json.loads(p.read_text()).get('exit_code')==0 for p in evidence.glob('*-startup-exit.json')):
                    raise RuntimeError('Actual fixture app exit was not measured from its owned process handle')
            if case == 'incomplete-stage':
                run([install / 'orbitchat-update.exe', 'recover-staging', case_root / 'updates'], case_root, runtime_env)
            if case == 'restart-failure':
                wait_for(lambda: (evidence/'0.1.0-exited.json').is_file() and json.loads((evidence/'0.1.0-exited.json').read_text())['pid']!=owner.pid)
                time.sleep(.5)
            if case == 'interruption':
                wait_for(lambda: (evidence/'0.1.0-exited.json').is_file() and json.loads((evidence/'0.1.0-exited.json').read_text())['pid']!=owner.pid)
                time.sleep(.5)
            case_result={'case': case, 'owner_exit_code': owner_code, 'owner_pid': owner.pid,
                'installed_version': version, 'app_sha256': sha(install / 'orbitchat.exe'),
                'helper_sha256': sha(install / 'orbitchat-update.exe'), 'transactions': len(transactions),
                'requests': Feed.requests, 'exit_code': 0}
            stop_owned_fixture_children(install,evidence)
            if args.installed_setup:
                wait_for(lambda:installer_identity_preserved(installed_windows_identity(installer_root),installer_identity,case_result['installed_version']),seconds=30)
                if not installer_identity_preserved(installed_windows_identity(installer_root),installer_identity,case_result['installed_version']):raise RuntimeError('Updater metadata/runtime version or retained installer identity differs')
                profile_record=json.loads((evidence/'0.1.0-exited.json').read_text())
                if Path(profile_record['profile_root'])!=profile_root or profile_sentinel.read_text()!='Owned profile retained through updater and uninstall':raise RuntimeError('Updater lost its actual owned profile sentinel')
                uninstallers=list((installer_root/'uninstall').glob('unins*.exe'))
                if len(uninstallers)!=1:raise RuntimeError('Installed updater lost its unique signed uninstaller')
                run([uninstallers[0],'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'],case_root,runtime_env)
                case_result['uninstaller_lock_release_seconds']=wait_windows_installation_idle(installer_root)
                if (install/'orbitchat.exe').exists():raise RuntimeError('Uninstall retained a managed runtime executable')
                if profile_sentinel.read_text()!='Owned profile retained through updater and uninstall':raise RuntimeError('Uninstall lost the updater profile')
                if install.exists():raise RuntimeError('Uninstall retained the current managed runtime')
                installed_windows_clean_namespace()
                case_result['installer_identity_preserved']=True
                case_result['profile_preserved']=True
                case_result['installed_uninstall_complete']=True
            manifest['cases'].append(case_result)
            save()
        server.shutdown()
        server.server_close()
    print('PASS: synthetic current-source updater protocol regression; historical/public binary qualification NOT RUN' if args.synthetic_pair else 'PASS: actual native private Authenticode/Ed25519 update cases' if private_mode else 'PASS: actual native fixture update cases, production signing NOT RUN', flush=True)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
