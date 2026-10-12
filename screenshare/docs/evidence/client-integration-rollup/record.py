import datetime,json,os,platform,subprocess,sys,time
from pathlib import Path
root=Path(os.environ.get('ORBI_BUILD_ROOT',Path(__file__).resolve().parent))
out=Path(os.environ.get('ORBI_EVIDENCE_DIR',root.parent/'evidence'));out.mkdir(exist_ok=True)
name,*command=sys.argv[1:]
start=time.time()
env=os.environ.copy();env.update(DISABLE_TELEMETRY='1',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',CARGO_TERM_COLOR='never')
with (out/(name+'.log')).open('wb') as log:
 child=subprocess.run(command,cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT)
value={'name':name,'command':command,'platform':platform.system(),'source':'local-process','exit_code':child.returncode,'result':'PASS' if child.returncode==0 else 'FAIL','started_at':datetime.datetime.fromtimestamp(start,datetime.timezone.utc).isoformat(),'duration_seconds':round(time.time()-start,3),'log':name+'.log'}
(out/(name+'.json')).write_text(json.dumps(value,indent=2))
print(json.dumps(value),flush=True);sys.exit(child.returncode)
