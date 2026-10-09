"""Start only a newly owned disposable backend stack; secrets stay in process env."""
import argparse,ipaddress,json,os,secrets,socket,subprocess
from urllib.parse import urlparse
from pathlib import Path
from fixture_networks import repair_subnet
root=Path(__file__).resolve().parents[3]
def port(udp=False):
    with socket.socket(type=socket.SOCK_DGRAM if udp else socket.SOCK_STREAM) as listener:
        listener.bind(('127.0.0.1',0));return listener.getsockname()[1]
ports={name:port() for name in ['POSTGRES_HOST_PORT','REDIS_HOST_PORT','MINIO_HOST_PORT','MINIO_CONSOLE_HOST_PORT','LIVEKIT_HOST_PORT','API_HOST_PORT']}
project='orbitchat-rust-'+secrets.token_hex(5)
environment=os.environ.copy();environment.update(DISABLE_TELEMETRY='1',POSTGRES_PASSWORD=secrets.token_hex(32),MINIO_ROOT_PASSWORD=secrets.token_hex(32),LIVEKIT_API_SECRET=secrets.token_hex(32),LIVEKIT_API_KEY='rustfixture',POSTGRES_USER='rust_fixture',POSTGRES_DB='rust_fixture',MINIO_ROOT_USER='rust_fixture')
environment.update({name:str(value) for name,value in ports.items()})
arguments=argparse.ArgumentParser();arguments.add_argument('--repair-owned-rtc',action='store_true');arguments.add_argument('--rtc-bind-ip',default='127.0.0.1');arguments.add_argument('--rtc-internal',action='store_true');arguments.add_argument('--network-subnet',help='Explicit unused private IPv4 subnet when Docker default pools are exhausted');arguments.add_argument('--output',default=str(root/'client/native/artifacts/backend-test'));arguments.add_argument('--wait',action='store_true');args=arguments.parse_args()
output=Path(args.output).resolve();output.relative_to(root/'client/native/artifacts');output.mkdir(parents=True,exist_ok=True)
args.network_subnet=repair_subnet(output,args.network_subnet,args.repair_owned_rtc)
rtc_address=ipaddress.ip_address(args.rtc_bind_ip)
if not (rtc_address.is_loopback or rtc_address.is_private):raise SystemExit('Fixture RTC binding must remain on a local or private test interface')
if args.repair_owned_rtc:
    owner=json.loads((output/'owner.json').read_text(encoding='utf-8'))
    project=owner['project'];ports=owner['ports']
    if not project.startswith('orbitchat-rust-'):
        raise SystemExit('Only the explicitly owned fixture can be reconfigured')
    def service_env(service):
        ids=subprocess.check_output(['docker','ps','-aq','--filter',f'label=com.docker.compose.project={project}','--filter',f'label=com.docker.compose.service={service}'],text=True).split()
        if len(ids)!=1:raise SystemExit('Expected exactly one owned service')
        inspected=json.loads(subprocess.check_output(['docker','inspect',ids[0]],text=True))[0]
        return dict(value.split('=',1) for value in inspected['Config']['Env'] if '=' in value)
    api_env=service_env('api');database=urlparse(api_env['ORBITCHAT_DATABASE_URL'])
    environment.update(POSTGRES_PASSWORD=database.password,POSTGRES_USER=database.username,POSTGRES_DB=database.path[1:],MINIO_ROOT_USER=api_env['ORBITCHAT_MINIO_ACCESS_KEY'],MINIO_ROOT_PASSWORD=api_env['ORBITCHAT_MINIO_SECRET_KEY'],LIVEKIT_API_KEY=api_env['ORBITCHAT_LIVEKIT_API_KEY'],LIVEKIT_API_SECRET=api_env['ORBITCHAT_LIVEKIT_API_SECRET'])
    environment.update({name:str(value) for name,value in ports.items()})
ports['LIVEKIT_RTC_TCP_PORT']=port();ports['LIVEKIT_RTC_UDP_PORT']=port(True)
override=output/'compose.native.json'
storage=json.loads((root/'client/scripts/test-storage-services.json').read_text())['services']
for name,suffix in [('minio','storage'),('minio-init','storage-init')]:storage[name]['image']=project+'-'+suffix
override.write_text(json.dumps({'services':{**storage,'api':{'environment':{'ORBITCHAT_ALLOWED_ORIGINS':'["orbitchat://app"]','ORBITCHAT_AUTH_RATE_LIMIT_ATTEMPTS':'100','ORBITCHAT_LIVEKIT_PUBLIC_URL':f'ws://127.0.0.1:{ports["LIVEKIT_HOST_PORT"]}'}},'livekit':{'command':['--dev','--bind','0.0.0.0']+([] if args.rtc_internal else ['--node-ip',str(rtc_address)]),'environment':{'LIVEKIT_CONFIG':f'rtc:\n  tcp_port: {ports["LIVEKIT_RTC_TCP_PORT"]}\n  udp_port: {ports["LIVEKIT_RTC_UDP_PORT"]}\n  use_external_ip: false\nlogging:\n  level: info\n'},'ports':[] if args.rtc_internal else [f'{rtc_address}:{ports["LIVEKIT_RTC_TCP_PORT"]}:{ports["LIVEKIT_RTC_TCP_PORT"]}/tcp',f'{rtc_address}:{ports["LIVEKIT_RTC_UDP_PORT"]}:{ports["LIVEKIT_RTC_UDP_PORT"]}/udp']}}}),encoding='utf-8')
public={'project':project,'api':f'http://127.0.0.1:{ports["API_HOST_PORT"]}/api/v1/','media':f'ws://127.0.0.1:{ports["LIVEKIT_HOST_PORT"]}','storage':f'http://127.0.0.1:{ports["MINIO_HOST_PORT"]}','ports':ports}
if args.network_subnet:
    subnet=ipaddress.ip_network(args.network_subnet)
    if subnet.version!=4 or not subnet.is_private or subnet.is_loopback or subnet.prefixlen<24:
        raise SystemExit('Fixture subnet must be a private IPv4 /24 or smaller network')
    config=json.loads(override.read_text(encoding='utf-8'))
    config['networks']={'dev':{'ipam':{'config':[{'subnet':str(subnet)}]}}}
    override.write_text(json.dumps(config),encoding='utf-8')
(output/'owner.json').write_text(json.dumps(public,indent=2),encoding='utf-8')
command=['docker','compose','-p',project,'-f',str(root/'compose.yaml'),'-f',str(override),'up','-d']+(['--no-deps','livekit'] if args.repair_owned_rtc else ['--build'])
if args.wait:command+=['--wait','--wait-timeout','180']
subprocess.run(command,cwd=root,env=environment,check=True)
print(json.dumps(public))
