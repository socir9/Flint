import hashlib,json,os,platform,subprocess,sys,time
from pathlib import Path
native=Path(__file__).resolve().parents[2];os.chdir(native)
host=platform.system().lower();out=Path(__file__).parent/host;out.mkdir(exist_ok=True)
os.environ.update(DISABLE_TELEMETRY='1',CARGO_BUILD_JOBS='1',RUST_TEST_THREADS='1',ORBITCHAT_POLISH_ARTIFACT_DIR=str(out/'ui'))
files=[*native.rglob('*.rs'),native/'Cargo.toml',native/'Cargo.lock',native/'update-helper/Cargo.toml',*native.joinpath('ui').rglob('*.slint'),*native.joinpath('assets/emoji').glob('*'),*native.joinpath('assets/sounds').glob('*'),*native.joinpath('scripts').glob('*.py'),*native.joinpath('tests').glob('*.mjs')]
files=[p for p in files if p.is_file() and 'artifacts' not in p.relative_to(native).parts and 'target' not in p.relative_to(native).parts]
inventory={p.relative_to(native).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
commands=[['cargo','fmt','--all','--','--check'],['cargo','test','--workspace','--locked'],['cargo','clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings'],[sys.executable,'scripts/test_package_version.py'],['cargo','run','--locked','--bin','orbitchat','--','--verify-ui'],['cargo','run','--locked','--bin','orbitchat','--','--verify-ux'],['node','--test','tests/theme-contract.test.mjs']]
report={'source':'local-process','platform':platform.platform(),'environment':{'RUST_TEST_THREADS':'1','CARGO_BUILD_JOBS':'1','DISABLE_TELEMETRY':'1','UI':'offscreen','audio':'synthetic'},'native_source_sha256':inventory,'checks':[]}
for index,command in enumerate(commands):
    log=out/f'check-{index:02}.log';start=time.monotonic()
    with log.open('w',encoding='utf-8') as stream:r=subprocess.run(command,stdout=stream,stderr=subprocess.STDOUT)
    entry={'command':command,'exit_code':r.returncode,'seconds':round(time.monotonic()-start,2),'log':str(log.relative_to(native))}
    report['checks'].append(entry);(out/'results.json').write_text(json.dumps(report,indent=2),encoding='utf-8');print(json.dumps(entry),flush=True)
    if r.returncode:sys.exit(r.returncode)
assert all(hashlib.sha256((native/p).read_bytes()).hexdigest()==sha for p,sha in inventory.items()),'Source changed during verification'
