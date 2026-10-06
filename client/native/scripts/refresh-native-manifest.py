"""Renew signed metadata only on the trusted Windows signing host; keys never leave it."""
import argparse,base64,getpass,hashlib,json,os,re,shutil,subprocess,tempfile,urllib.request
from pathlib import Path
NATIVE=Path(__file__).resolve().parents[1]
REPOSITORY=NATIVE.parent.parent
SOURCE='https://ghostdrive.zapto.org/native/'
SECRETS=('ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64','SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD')
def sha(data):return hashlib.sha256(data).hexdigest()
def unchanged(before,after):
    if before['keyId']!=after['keyId']:raise RuntimeError('Refresh cannot rotate the signing key')
    old=dict(before['payload']);new=dict(after['payload'])
    for field in ['publishedAt','expiresAt']:old.pop(field);new.pop(field)
    if old!=new:raise RuntimeError('Refresh changed immutable release metadata')
def command(arguments,environment,stdin=None):
    result=subprocess.run(list(map(str,arguments)),cwd=REPOSITORY,env=environment,input=stdin,capture_output=True,text=True)
    if result.returncode:raise RuntimeError('Metadata operation failed: '+Path(arguments[0]).name)
    return result.stdout
def fetch():
    url=SOURCE+'native-update-manifest.json'
    with urllib.request.urlopen(url,timeout=30)as response:
        if response.status!=200 or response.geturl()!=url:raise RuntimeError('Canonical HTTPS current endpoint required')
        data=response.read(256*1024+1)
    if len(data)>256*1024:raise RuntimeError('Metadata exceeds bound')
    return data
def publication_program(old_hash,new_bytes):
    # Only public signed bytes cross SSH; the remote publication writer has no key.
    return f'''import base64,fcntl,hashlib,json,os,uuid
from pathlib import Path
root=Path('/var/www/html/orbitchat-native')
current=root/'native-update-manifest.json'
if root.resolve()!=root or root.is_symlink() or current.is_symlink() or not current.is_file():raise RuntimeError('Unsafe publication path')
new=base64.b64decode({base64.b64encode(new_bytes).decode()!r})
lock_path=root/'.publication.lock'
if lock_path.is_symlink() or (lock_path.exists() and not lock_path.is_file()):raise RuntimeError('Unsafe publication lock')
with lock_path.open('a')as lock:
 fcntl.flock(lock,fcntl.LOCK_EX)
 old=current.read_bytes()
 if hashlib.sha256(old).hexdigest()!={old_hash!r}:raise RuntimeError('Stale metadata CAS; current preserved')
 before=json.loads(old);after=json.loads(new)
 if before['keyId']!=after['keyId']:raise RuntimeError('Key rotation forbidden')
 a=dict(before['payload']);b=dict(after['payload'])
 for field in ['publishedAt','expiresAt']:a.pop(field);b.pop(field)
 if a!=b:raise RuntimeError('Immutable metadata changed')
 history=root/'metadata-history';history.mkdir(exist_ok=True)
 if history.is_symlink() or not history.is_dir() or history.resolve()!=history:raise RuntimeError('Unsafe metadata history')
 saved=history/(hashlib.sha256(old).hexdigest()+'.json')
 if saved.is_symlink():raise RuntimeError('Unsafe history entry')
 if saved.exists():
  if not saved.is_file() or saved.read_bytes()!=old:raise RuntimeError('Corrupt metadata history')
 else:
  with saved.open('xb')as stream:stream.write(old);stream.flush();os.fsync(stream.fileno())
 pending=root/('.refresh-'+uuid.uuid4().hex)
 with pending.open('xb')as stream:stream.write(new);stream.flush();os.fsync(stream.fileno())
 pending.chmod(0o644);os.replace(pending,current)
 fd=os.open(str(root),os.O_RDONLY);os.fsync(fd);os.close(fd)
print('Metadata current CAS complete')
'''
def publish(target,password_prompt,program):
    if not re.fullmatch(r'[A-Za-z0-9_.-]+@[A-Za-z0-9_.-]+',target):raise RuntimeError('Explicit user@host SSH target required')
    if password_prompt:
        import paramiko
        user,host=target.split('@');client=paramiko.SSHClient()
        # An unrelated malformed known_hosts record must not break this exact target;
        # never skip a matching invalid key or accept an unknown/changed target.
        found=False
        for line in (Path.home()/'.ssh/known_hosts').read_text().splitlines():
            if not line.strip()or line.lstrip().startswith('#'):continue
            names=line.split()[0].split(',')
            matching=host in names
            for name in names:
                if name.startswith('|1|'):
                    matching=matching or paramiko.HostKeys.hash_host(host,name)==name
            if not matching:continue
            entry=paramiko.hostkeys.HostKeyEntry.from_line(line)
            if not entry or not entry.key:raise RuntimeError('Invalid previously trusted target host key')
            kind=entry.key.get_name();existing=client.get_host_keys().lookup(host)
            if existing and kind in existing and existing[kind]!=entry.key:raise RuntimeError('Conflicting target host keys')
            client.get_host_keys().add(host,kind,entry.key);found=True
        if not found:raise RuntimeError('No previously trusted target host key')
        client.set_missing_host_key_policy(paramiko.RejectPolicy())
        password=getpass.getpass('SSH/sudo password (not stored): ')
        try:
            client.connect(host,username=user,password=password,look_for_keys=False,allow_agent=False,timeout=15)
            stdin,stdout,stderr=client.exec_command("sudo -S -p '' python3 -",timeout=60)
            stdin.write(password+'\n'+program);stdin.flush();stdin.channel.shutdown_write()
            output=stdout.read();stderr.read()
            if stdout.channel.recv_exit_status()!=0:raise RuntimeError('Remote metadata CAS failed; no key was sent')
        finally:password=None;client.close()
    else:
        command(['ssh','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes',target,'sudo','-n','python3','-'],os.environ.copy(),program)
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['public-trust','authority-tool','private-key-provider','expected-sha','output']:parser.add_argument('--'+name,required=True)
    parser.add_argument('--ssh-target');parser.add_argument('--ssh-password-prompt',action='store_true')
    args=parser.parse_args()
    if os.name!='nt' or os.environ.get('GITHUB_ACTIONS')=='true':raise RuntimeError('Trusted local Windows signing host required')
    clean={k:v for k,v in os.environ.items()if k not in SECRETS};clean['DISABLE_TELEMETRY']='1'
    head=command(['git','rev-parse','HEAD'],clean).strip()
    if not re.fullmatch('[0-9a-f]{40}',args.expected_sha) or head!=args.expected_sha or command(['git','status','--porcelain'],clean).strip():raise RuntimeError('Exact reviewed clean signing source required')
    policy=Path(args.public_trust).resolve();public=json.loads(policy.read_text(encoding='utf-8-sig'))
    if public.get('profile')!='private-self-signed' or public.get('source')!=SOURCE or len(public.get('keys',{}))!=1:raise RuntimeError('Exact pinned private stable public policy required')
    output=Path(args.output).resolve()
    if not output.is_relative_to((NATIVE/'artifacts').resolve())or output.exists():raise RuntimeError('New owned evidence output required')
    output.mkdir(parents=True);prior=fetch();(output/'previous-current.json').write_bytes(prior)
    before=json.loads(prior);key_id=before['keyId']
    if key_id not in public['keys']:raise RuntimeError('Current signing key is not pinned')
    with tempfile.TemporaryDirectory(prefix='orbitchat-reviewed-refresh-')as directory:
        provider=Path(directory)/'provider.ps1';shutil.copy2(NATIVE/'scripts/private-release-material.ps1',provider)
        material=command(['pwsh','-NoProfile','-NonInteractive','-File',provider,'-Action','emit-key','-Directory',args.private_key_provider,'-RepositoryRoot',REPOSITORY],clean).strip()
        try:command([args.authority_tool,'refresh-manifest','--config',policy,'--previous-manifest',output/'previous-current.json','--key-id',key_id,'--key-source','stdin','--hours','720','--output',output/'native-update-manifest.json'],clean,material)
        finally:material=None
    signed=(output/'native-update-manifest.json').read_bytes();after=json.loads(signed);unchanged(before,after)
    if command(['git','rev-parse','HEAD'],clean).strip()!=head or command(['git','status','--porcelain'],clean).strip():raise RuntimeError('Signing source changed during refresh')
    command([args.authority_tool,'verify-manifest','--config',policy,'--manifest',output/'native-update-manifest.json'],clean)
    published=False
    if args.ssh_target:
        publish(args.ssh_target,args.ssh_password_prompt,publication_program(sha(prior),signed))
        actual=fetch()
        if actual!=signed:raise RuntimeError('Public current differs from verified signed refresh')
        (output/'public-current.json').write_bytes(actual)
        command([args.authority_tool,'verify-manifest','--config',policy,'--manifest',output/'public-current.json'],clean);published=True
    (output/'receipt.json').write_text(json.dumps({'source':'local-process','source_head':head,'release_version':after['payload']['releaseVersion'],'immutable_artifacts_unchanged':True,'key_id':key_id,'validity_hours':720,'old_sha256':sha(prior),'new_sha256':sha(signed),'published':published,'public_verified':published,'private_key_sent_to_server':False,'expires_at':after['payload']['expiresAt']},indent=2)+'\n')
    print('PASS signed same-version metadata refresh'+(' and public CAS verification'if published else ' prepared; publication not run'))
if __name__=='__main__':main()
