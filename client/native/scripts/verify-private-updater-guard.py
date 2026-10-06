"""Check configured private identity and the intentional disabled-trust negative gate.

Positive configured updating is a separate real installed signed update matrix.
This diagnostic never changes trust, contacts a feed, builds or acquires keys.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
from urllib.parse import urlparse

GUARD_MESSAGE='This migration verification requires disabled production trust; no real feed was contacted'
NATIVE=Path(__file__).resolve().parents[1]


def validate_identities(application,helper,public):
    spec=importlib.util.spec_from_file_location('private_guard_public_policy',NATIVE/'scripts/build-windows-installer.py')
    inspector=importlib.util.module_from_spec(spec);spec.loader.exec_module(inspector)
    policy=inspector.public_configuration(public)
    source=urlparse(policy.get('source') or '')
    if (policy.get('profile')!='private-self-signed' or source.scheme!='https' or not source.hostname or
            source.username is not None or source.password is not None or source.query or source.fragment or
            not isinstance(policy.get('keys'),dict) or not policy['keys']):
        raise RuntimeError('Private guard requires configured private HTTPS public trust')
    digest=hashlib.sha256(json.dumps(policy,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode('utf-8')).hexdigest()
    for actual,name in [(application,'OrbitChat'),(helper,'OrbitChat native updater')]:
        if (actual.get('name')!=name or actual.get('runtime')!='Rust' or actual.get('javascript_runtime') is not False or
                actual.get('update_profile')!='private-self-signed' or actual.get('update_trust_identity')!=digest or
                actual.get('update_trust_public')!=policy):
            raise RuntimeError('Actual native private application/helper identity or embedded policy differs')
    # The application exposes its configured source in update_trust_public;
    # the independent helper additionally exposes the explicit boolean.
    if (helper.get('source_configured') is not True or
            ('source_configured' in application and application['source_configured'] is not True) or
            not isinstance(application.get('version'),str) or not application['version'] or
            helper.get('version')!=application['version']):
        raise RuntimeError('Actual application/helper source configuration or versions differ')
    return {'version':application['version'],'update_trust_identity':digest,'profile':'private-self-signed',
            'application_source_configured_from_public_policy':True,'helper_source_configured':True}


def validate_guard_result(result):
    expected=f'Error: "{GUARD_MESSAGE}"'
    errors=[line.strip() for line in result.stderr.splitlines() if line.strip().startswith('Error:')]
    if result.returncode!=1 or errors!=[expected]:
        raise RuntimeError('Private updater guard requires exit 1 and the exact disabled-trust error; unrelated failure/success is rejected')


def verify_private_guard(binary,public_trust):
    binary=Path(binary).resolve()
    helper=binary.with_name('orbitchat-update.exe' if binary.suffix.lower()=='.exe' else 'orbitchat-update')
    if not binary.is_file() or not helper.is_file():raise RuntimeError('Actual native application and adjacent helper are required')
    policy=json.loads(Path(public_trust).read_text(encoding='utf-8-sig'))
    environment={name:value for name,value in os.environ.items() if not name.upper().startswith('SIGNING_') and
                 name.upper() not in {'ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64','ORBITCHAT_PRIVATE_KEY_PROVIDER'}}
    environment['DISABLE_TELEMETRY']='1'
    def run(executable,action):
        return subprocess.run([str(executable),action],cwd=binary.parent,env=environment,capture_output=True,text=True,
                              timeout=180,creationflags=subprocess.CREATE_NO_WINDOW if os.name=='nt' else 0)
    identities=[]
    for executable in [binary,helper]:
        result=run(executable,'--build-info')
        if result.returncode!=0:raise RuntimeError('Actual native identity probe failed; negative guard was not accepted')
        identities.append(json.loads(result.stdout))
    identity=validate_identities(*identities,policy)
    result=run(binary,'--verify-updater');validate_guard_result(result)
    return {**identity,'source':'local-process','kind':'private-updater-disabled-trust-negative-guard',
            'guard_exit_code':result.returncode,'guard_message':GUARD_MESSAGE,
            'positive_configured_update_executed':False,
            'positive_coverage':'Separate real installed signed update matrix'}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary',type=Path)
    parser.add_argument('--public-trust',type=Path,required=True)
    args=parser.parse_args()
    result=verify_private_guard(args.binary,args.public_trust)
    print(json.dumps(result,sort_keys=True))
    print('PASS: configured private identities match; exact disabled-trust negative guard succeeded. '
          'Positive configured updating is checked separately by the real installed signed matrix.')
    return 0


if __name__=='__main__':raise SystemExit(main())
