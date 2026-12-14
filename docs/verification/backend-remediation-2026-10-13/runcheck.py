import datetime, json, os, platform, subprocess, sys
from pathlib import Path
root=Path('/workspace/work/backend-remediation')
label=sys.argv[1]; command=sys.argv[2:]
if command and command[0]=='--': command=command[1:]
start=datetime.datetime.now(datetime.UTC)
with (root/f'{label}.log').open('w') as log:
    result=subprocess.run(command,stdout=log,stderr=subprocess.STDOUT,check=False)
receipt={'label':label,'command':command,'cwd':os.getcwd(),'platform':platform.system(),
         'environment':'isolated Codex Cloud / Docker','source':'local-process',
         'started':start.isoformat(),'finished':datetime.datetime.now(datetime.UTC).isoformat(),
         'exit_code':result.returncode,'result':'PASS' if result.returncode==0 else 'FAIL',
         'artifact':f'{label}.log'}
(root/f'{label}.json').write_text(json.dumps(receipt,indent=2)+'\n')
print(json.dumps(receipt,indent=2))
sys.exit(result.returncode)
