import json,subprocess
names=['flint-audio-029-'+suffix for suffix in ('api','livekit','minio','redis','postgres')]
def command(*args):return subprocess.check_output(['docker',*args],text=True).strip()
def unrelated():
    ids=command('ps','-q').split()
    if not ids:return {}
    data=json.loads(command('inspect',*ids))
    return {x['Id']:x['State']['StartedAt'] for x in data if x['Name'].lstrip('/') not in names}
before=unrelated()
owned=json.loads(command('inspect',*names))
assert len(owned)==5
assert all(x['Config']['Labels'].get('orbitchat.task')=='cross-platform-audio-029' for x in owned)
subprocess.run(['docker','stop','--time','10',*names],check=True)
after=json.loads(command('inspect',*names))
assert all(not x['State']['Running'] for x in after)
assert unrelated()==before
print(json.dumps({'result':'PASS','stopped_owned_containers':names,'unrelated_running_containers_unchanged':True,'unrelated_count':len(before)}))
