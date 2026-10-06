"""Local canonical unsigned -> sign -> verify -> repack -> metadata -> publish.

Only finalized local build inputs are accepted. Private material lives in the
credential child environment/stdin; no secret is argv or written to artifacts.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

SECRETS=('SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64')

def run(command,cwd,environment,stdin=None):
    result=subprocess.run(command,cwd=cwd,env=environment,input=stdin,capture_output=True,text=True)
    if result.returncode:
        # Signing/provider diagnostic text may contain sensitive runtime details.
        raise RuntimeError('Canonical release phase failed: '+Path(command[0]).name)
    return result.stdout

def main():
    native=Path(__file__).resolve().parents[1]
    parser=argparse.ArgumentParser()
    for name in ('unsigned-windows','arch','public-trust','key-id','version','minimum','source-ref','output','feed-dir'):
        parser.add_argument('--'+name,required=True)
    parser.add_argument('--expected-current-sha256')
    parser.add_argument('--private-key-provider', help='Private profile only: protected DPAPI directory; never a private key value')
    args=parser.parse_args()
    if os.name!='nt':raise RuntimeError('Canonical production signing requires Windows')
    private={name:os.environ.get(name) for name in SECRETS}
    thumb=os.environ.get('SIGNING_CERTIFICATE_THUMBPRINT')
    public=Path(args.public_trust).resolve()
    cfg=json.loads(public.read_text())
    if args.private_key_provider:
        if cfg.get('profile')!='private-self-signed':raise RuntimeError('DPAPI private provider is restricted to the private profile')
        if not thumb:
            receipt=json.loads((Path(args.private_key_provider)/'certificate-public.json').read_text())
            thumb=receipt['thumbprint']
    if (not private['ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64'] and not args.private_key_provider) or not (thumb or (private['SIGNING_CERTIFICATE_PFX_BASE64'] and private['SIGNING_CERTIFICATE_PASSWORD'])):
        raise RuntimeError('Production signing credential material is unavailable')
    clean=os.environ.copy()
    for name in SECRETS:clean.pop(name,None)
    clean.pop('SIGNING_CERTIFICATE_THUMBPRINT',None)
    clean['DISABLE_TELEMETRY']='1'
    repository=native.parent.parent
    head=run(['git','rev-parse','HEAD'],repository,clean).strip()
    if run(['git','status','--porcelain'],repository,clean).strip():raise RuntimeError('Production source must be clean and committed')
    public=Path(args.public_trust).resolve()
    cfg=json.loads(public.read_text())
    private_profile=cfg.get('profile')=='private-self-signed'
    if cfg.get('profile') not in {'production','private-self-signed'}:raise RuntimeError('Release rejects development/fixture trust')
    if not (args.source_ref=='refs/heads/main' or args.source_ref.startswith('refs/tags/v') or (private_profile and args.source_ref in {'refs/heads/integration','refs/heads/feat/private-self-signed-release','refs/heads/release/0.1.1-live','refs/heads/fix/updater-automation-metadata'})):raise RuntimeError('Production source requires an approved release ref')
    if run(['git','rev-parse',args.source_ref+'^{commit}'],repository,clean).strip()!=head:raise RuntimeError('Release ref does not identify the reviewed source HEAD')
    output=Path(args.output).resolve()
    if not output.is_relative_to((native/'artifacts').resolve()) or output.exists():raise RuntimeError('New production output must be under native/artifacts')
    unsigned=Path(args.unsigned_windows).resolve();arch=Path(args.arch).resolve();public=Path(args.public_trust).resolve()
    cfg=json.loads(public.read_text())
    if cfg.get('profile') not in {'production','private-self-signed'}:raise RuntimeError('Release rejects development/fixture trust')
    target=Path(clean.get('CARGO_TARGET_DIR',str(native/'target')))
    if not target.is_absolute():target=native/target
    tool=target/'release/orbitchat-release.exe'
    if not tool.is_file():raise RuntimeError('Build the release authority with no credentials first')
    output.mkdir()
    context=dict(clean,EXPECTED_REPOSITORY='socir9/OrbitChat',EXPECTED_SHA=head,EXPECTED_REF=args.source_ref,EXPECTED_RUN_ID='local-'+head,EXPECTED_RUN_ATTEMPT='1')
    provenance=output/'UNSIGNED_PROVENANCE.json'
    run(['pwsh','-NoProfile','-NonInteractive','-File',str(native/'scripts/native-release-provenance.ps1'),'-Mode','unsigned','-Payload',str(unsigned),'-Output',str(provenance),'-PublicTrust',str(public)],native,context)
    with tempfile.TemporaryDirectory(prefix='orbitchat-isolated-signing-') as directory:
        isolated=Path(directory);work=isolated/'payload';work.mkdir();signed=isolated/'signed';signed.mkdir()
        # Origin/complete ZIP namespace/hash verification happened with no secrets.
        with zipfile.ZipFile(unsigned) as archive:
            for name in ('orbitchat.exe','orbitchat-update.exe'):
                with (work/name).open('xb') as stream:stream.write(archive.read(name))
        signer=isolated/'trusted-signing.ps1';shutil.copy2(native/'scripts/windows-authenticode-sign.ps1',signer)
        policy=isolated/'public-trust.json';shutil.copy2(public,policy)
        credentials=dict(clean)
        for name in SECRETS[:2]:
            if private[name]:credentials[name]=private[name]
        if thumb:credentials['SIGNING_CERTIFICATE_THUMBPRINT']=thumb
        run(['pwsh','-NoProfile','-NonInteractive','-File',str(signer),'-InputDirectory',str(work),'-PublicTrust',str(policy),'-Output',str(isolated/'signature.json')],isolated,credentials)
        record=json.loads((isolated/'signature.json').read_text(encoding='utf-8-sig'))
        source=json.loads(provenance.read_text(encoding='utf-8-sig'));source['stage']='signed';source['unsigned_archive_sha256']=source.pop('archive_sha256');source['executables']=record['executables']
        signed_provenance=output/'SIGNED_APPLICATION_PROVENANCE.json';signed_provenance.write_text(json.dumps(source,indent=2))
        for name in ('orbitchat.exe','orbitchat-update.exe'):shutil.copy2(work/name,signed/name)
        package=output/('OrbitChat-Rust-'+args.version+'-native-runtime-windows-x86_64.zip')
        run(['python',str(native/'scripts/repack-signed-windows.py'),'--unsigned',str(unsigned),'--signed',str(signed),'--output',str(package)],native,clean)
    final=output/'FINAL_PROVENANCE.json'
    run(['pwsh','-NoProfile','-NonInteractive','-File',str(native/'scripts/native-release-provenance.ps1'),'-Mode','final','-Payload',str(package),'-Output',str(final),'-UnsignedManifest',str(provenance),'-SignedManifest',str(signed_provenance),'-UnsignedArchive',str(unsigned),'-PublicTrust',str(public)],native,context)
    if args.private_key_provider:
        # Source/ref and complete signed package provenance have passed with no metadata key.
        with tempfile.TemporaryDirectory(prefix='orbitchat-isolated-key-provider-') as directory:
            isolated_provider=Path(directory)/'reviewed-provider.ps1'
            shutil.copy2(native/'scripts/private-release-material.ps1',isolated_provider)
            private['ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64']=run(['pwsh','-NoProfile','-NonInteractive','-File',str(isolated_provider),'-Action','emit-key','-Directory',args.private_key_provider,'-RepositoryRoot',str(repository)],Path(directory),clean).strip()
    metadata=output/'native-update-manifest.json'
    run([str(tool),'manifest','--config',str(public),'--windows',str(package),'--arch',str(arch),'--version',args.version,'--minimum',args.minimum,'--key-id',args.key_id,'--key-source','stdin','--output',str(metadata)],native,clean,stdin=private['ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64'])
    feed=Path(args.feed_dir).resolve()
    current=feed/'native-update-manifest.json'
    if current.is_file():
        old=json.loads(current.read_text())
        previous=feed/'releases'/old['payload']['releaseVersion']/'native-update-manifest.json'
        if old.get('keyId')==args.key_id:
            renewed=output/'retained-rollback-manifest.json'
            run([str(tool),'refresh-manifest','--config',str(public),'--previous-manifest',str(previous),'--key-id',args.key_id,'--key-source','stdin','--output',str(renewed)],native,clean,stdin=private['ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64'])
            run([str(tool),'publish-rollback','--config',str(public),'--manifest',str(renewed),'--feed-dir',str(feed),'--expected-current-sha256',hashlib.sha256(previous.read_bytes()).hexdigest()],native,clean)
        # Key rotation requires the retained old-key operator renewal first;
        # publish validates freshness and the installed public key roster.
    command=[str(tool),'publish','--config',str(public),'--windows',str(package),'--arch',str(arch),'--manifest',str(metadata),'--feed-dir',args.feed_dir]
    if args.expected_current_sha256:command+=['--expected-current-sha256',args.expected_current_sha256]
    run(command,native,clean)
    (output/'release-receipt.json').write_text(json.dumps({'source':'local-process','head':head,'ref':args.source_ref,'version':args.version,'manifest_sha256':hashlib.sha256(metadata.read_bytes()).hexdigest(),'profile':cfg['profile'],'authenticode':'OS verified'},indent=2))
    print('PASS: signed/verified native production release published')

if __name__=='__main__':
    try:main()
    except Exception as error:
        print('FAIL: '+str(error))
        raise SystemExit(1)
