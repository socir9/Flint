"""Replace only the inspected API image; never serialize secrets into evidence."""
from pathlib import Path
import hashlib,json,os,subprocess,time,sys
TASK=Path('/home/scr/flint-release-0.2.22')
OLD='sha256:31edac0c8927e482d6bba6d8cf0a0731a8edf2c7ccb68fbe93dd90024f2b9472'
NEW='orbitchat-api:flint-0.2.22-password8'
NAME='orbitchat-production-api-1'
def inspect(name):return json.loads(subprocess.check_output(['docker','inspect',name]))[0]
def run(args):
    child=subprocess.run(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    if child.returncode:raise RuntimeError('Command failed: '+args[0]+' '+args[1]+'; exit '+str(child.returncode))
    return child.stdout
before=inspect(NAME)
assert before['Image']==OLD,'Running image changed since preparation'
labels=before['Config']['Labels'];files=labels['com.docker.compose.project.config_files'].split(',')
for file in files:assert Path(file).is_absolute() and Path(file).is_file()
others={name:inspect(name)['Id'] for name in ['orbitchat-production-postgres-1','orbitchat-production-redis-1','orbitchat-production-minio-1','orbitchat-production-livekit-1','matrix-caddy-1']}
assert labels['com.docker.compose.project']=='orbitchat-production'
override=TASK/'api-password8.override.json';override.write_text(json.dumps({'services':{'api':{'image':NEW}}}))
rollback=TASK/'api-rollback.override.json';rollback.write_text(json.dumps({'services':{'api':{'image':OLD}}}))
def compose(path):
    command=['docker','compose','-p','orbitchat-production','--project-directory',labels['com.docker.compose.project.working_dir']]
    for file in [*files,str(path)]:command+=['-f',file]
    return command
run(compose(override)+['config','--quiet'])
os.chmod(override,0o644);os.chmod(rollback,0o600)
run(['docker','image','tag',OLD,'orbitchat-api:before-flint-0.2.22-password8'])
run(compose(override)+['up','-d','--no-deps','--pull','never','api'])
try:
    deadline=time.monotonic()+45
    while True:
        after=inspect(NAME)
        if after['State'].get('Health',{}).get('Status')=='healthy':break
        if time.monotonic()>=deadline:raise RuntimeError('New API did not become healthy')
        time.sleep(1)
    check='from orbitchat.auth.schemas import RegisterRequest,ChangePasswordRequest;from orbitchat.auth.security import PasswordManager;PasswordManager.validate_password("".join(chr(i) for i in range(97,105)),"river");assert RegisterRequest.model_fields["password"].metadata[0].min_length==8;assert ChangePasswordRequest.model_fields["new_password"].metadata[0].min_length==8;print("password8: PASS")'
    run(['docker','exec',NAME,'python','-c',check])
    assert all(inspect(name)['Id']==identity for name,identity in others.items())
    assert after['Mounts']==before['Mounts']
    assert set(after['NetworkSettings']['Networks'])==set(before['NetworkSettings']['Networks'])
except Exception:
    run(compose(rollback)+['up','-d','--no-deps','--pull','never','api'])
    raise
result={'result':'PASS','old_image':OLD,'new_image':after['Image'],'new_tag':NEW,'backend_policy_minimum':8,'api_healthy':True,'other_services_unchanged':True,'volumes_retained':True,'rollback_image_retained':True,'no_migration':True}
(TASK/'backend-deployment.json').write_text(json.dumps(result,indent=2));print(json.dumps(result))
