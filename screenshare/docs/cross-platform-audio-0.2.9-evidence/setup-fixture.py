"""Owned disposable Linux services; no production containers, mounts or credentials."""
from pathlib import Path
import json,os,secrets,socket,subprocess,time,urllib.request

root=Path('/home/scr/flint-audio-0.2.9-20261012')
assert root.resolve()==root
label='orbitchat.task=cross-platform-audio-029'
prefix='flint-audio-029-'
def run(*args,**kwargs):return subprocess.run(args,check=True,**kwargs)
def image(tag):return subprocess.check_output(['docker','image','inspect',tag,'--format','{{.Id}}'],text=True).strip()
for port in range(38480,38488):
    with socket.socket() as sock:sock.bind(('127.0.0.1',port))
with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as sock:sock.bind(('192.168.1.16',38483))
assert not subprocess.check_output(['docker','ps','-aq','--filter','label='+label],text=True).strip()
secrets_file=root/'fixture.env'
assert not secrets_file.exists()
password=secrets.token_hex(24); key=secrets.token_hex(32)
values={
 'POSTGRES_DB':'cross_audio','POSTGRES_USER':'cross_audio','POSTGRES_PASSWORD':password,
 'MINIO_ROOT_USER':'cross_audio','MINIO_ROOT_PASSWORD':password,
 'ORBITCHAT_ENVIRONMENT':'test','ORBITCHAT_DATABASE_URL':f'postgresql+asyncpg://cross_audio:{password}@127.0.0.1:38484/cross_audio',
 'ORBITCHAT_REDIS_URL':'redis://127.0.0.1:38485/0',
 'ORBITCHAT_MINIO_ENDPOINT':'127.0.0.1:38486','ORBITCHAT_MINIO_PUBLIC_ENDPOINT':'127.0.0.1:38486',
 'ORBITCHAT_MINIO_ACCESS_KEY':'cross_audio','ORBITCHAT_MINIO_SECRET_KEY':password,
 'ORBITCHAT_LIVEKIT_URL':'http://127.0.0.1:38481','ORBITCHAT_LIVEKIT_PUBLIC_URL':'ws://127.0.0.1:38481',
 'ORBITCHAT_LIVEKIT_API_KEY':'cross_audio','ORBITCHAT_LIVEKIT_API_SECRET':key,
 'ORBITCHAT_AUTH_RATE_LIMIT_ATTEMPTS':'100','ORBITCHAT_MEDIA_TOKEN_RATE_LIMIT_ATTEMPTS':'100',
 'ORBITCHAT_ALLOWED_ORIGINS':'["orbitchat://app"]','DISABLE_TELEMETRY':'1',
}
with secrets_file.open('x') as f:f.write(''.join(k+'='+v+'\n' for k,v in values.items()))
os.chmod(secrets_file,0o600)
config=root/'livekit.yaml'
config.write_text(f'''port: 38481
bind_addresses: ["127.0.0.1"]
rtc:
  node_ip: 192.168.1.16
  use_external_ip: false
  tcp_port: 38482
  udp_port: 38483
  ips:
    includes: ["192.168.1.16/32"]
room:
  empty_timeout: 5
  departure_timeout: 3
webhook:
  api_key: cross_audio
  urls: ["http://127.0.0.1:38480/api/v1/media/webhooks/livekit"]
keys:
  cross_audio: {key}
logging:
  level: warn
  json: true
''')
os.chmod(config,0o600)
images={name:image(tag) for name,tag in {
 'postgres':'postgres:18.1-alpine','redis':'redis:8.4.0-alpine',
 'minio':'orbitchat-minio:7aac2a2','livekit':'livekit/livekit-server:latest',
 'api':'flint-audio-backend:0.2.9'}.items()}
def start(name,args):
    run('docker','run','-d','--name',prefix+name,'--network','host','--label',label,
        '--label','com.centurylinklabs.watchtower.enable=false','--env-file',str(secrets_file),*args,
        stdout=subprocess.DEVNULL)
start('postgres',[images['postgres'],'postgres','-p','38484','-c','listen_addresses=127.0.0.1'])
start('redis',[images['redis'],'redis-server','--bind','127.0.0.1','--port','38485'])
start('minio',[images['minio'],'server','--address','127.0.0.1:38486','--console-address','127.0.0.1:38487','/data'])
start('livekit',['-v',f'{config}:/fixture.yaml:ro',images['livekit'],'--config','/fixture.yaml'])
for _ in range(40):
    status=subprocess.run(['docker','exec',prefix+'postgres','pg_isready','-U','cross_audio','-p','38484'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    if status.returncode==0:break
    time.sleep(.5)
else:raise RuntimeError('Disposable PostgreSQL not ready')
run('docker','run','--rm','--network','host','--env-file',str(secrets_file),images['api'],'alembic','upgrade','head')
run('docker','run','--rm','--network','host','--env-file',str(secrets_file),images['api'],'python','-c',
    'import os;from minio import Minio;m=Minio(os.environ["ORBITCHAT_MINIO_ENDPOINT"],access_key=os.environ["ORBITCHAT_MINIO_ACCESS_KEY"],secret_key=os.environ["ORBITCHAT_MINIO_SECRET_KEY"],secure=False);m.make_bucket("orbitchat")')
start('api',[images['api'],'uvicorn','orbitchat.app:app','--host','127.0.0.1','--port','38480'])
for _ in range(50):
    try:
        with urllib.request.urlopen('http://127.0.0.1:38480/health/ready',timeout=2) as response:
            assert response.status==200
        break
    except Exception:time.sleep(.5)
else:raise RuntimeError('Disposable API not ready')
receipt={'result':'PASS','owned_container_prefix':prefix,'images':images,'api_port':38480,'signal_port':38481,
         'rtc_tcp_port':38482,'rtc_udp_port':38483,'production_services_changed':False}
(root/'fixture-receipt.json').write_text(json.dumps(receipt,indent=2)+'\n')
print(json.dumps(receipt))
