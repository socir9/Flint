"""Headless Rust acceptance inside the owned API network namespace, no host devices."""
import argparse,json,os,selectors,socket,socketserver,subprocess,threading
from pathlib import Path
root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser();parser.add_argument('--owner',default=str(root/'artifacts/backend-test/owner.json'));parser.add_argument('--binary')
parser.add_argument('--benchmark-output');parser.add_argument('--benchmark-seconds',type=int,default=10);parser.add_argument('--benchmark-repetitions',type=int,default=3);parser.add_argument('--allow-debug',action='store_true');args=parser.parse_args()
owner_path=Path(args.owner);owner=json.loads(owner_path.read_text())
assert owner['project'].startswith('orbitchat-rust-'),'Only the owned disposable fixture is supported'
class Relay(socketserver.BaseRequestHandler):
    def handle(self):
        with socket.create_connection(self.server.target,timeout=10) as remote,selectors.DefaultSelector() as selector:
            selector.register(self.request,selectors.EVENT_READ,remote);selector.register(remote,selectors.EVENT_READ,self.request)
            while True:
                for key,_ in selector.select(10):
                    try:
                        data=key.fileobj.recv(65536)
                        if not data:return
                        key.data.sendall(data)
                    except (ConnectionResetError,BrokenPipeError):
                        return  # Normal peer close while drained RTC observers disconnect.
class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address=True
    daemon_threads=True
servers=[]
try:
    for service,target_port,public_port in [('livekit',7880,owner['ports']['LIVEKIT_HOST_PORT']),('minio',9000,owner['ports']['MINIO_HOST_PORT'])]:
        server=Server(('127.0.0.1',public_port),Relay);server.target=(service,target_port);threading.Thread(target=server.serve_forever,daemon=True).start();servers.append(server)
    owner['api']='http://127.0.0.1:8000/api/v1/'
    owner['owned_benchmark']=bool(args.benchmark_output)
    config=owner_path.with_name('linux-owner.json');config.write_text(json.dumps(owner),encoding='utf-8')
    binary=Path(args.binary) if args.binary else Path(os.environ['CARGO_TARGET_DIR'])/'release/orbitchat'
    if args.benchmark_output:
        command=['python','scripts/measure-native.py','--binary',str(binary),'--owner',str(config),
                 '--output',args.benchmark_output,'--seconds',str(args.benchmark_seconds),'--repetitions',str(args.benchmark_repetitions)]
        if args.allow_debug:command+=['--allow-debug']
        subprocess.run(command,cwd=root,check=True)
    else:
        for action in ['--verify-api','--verify-live-ui']:
            subprocess.run([str(binary),action,str(config)],cwd=root,check=True)
        subprocess.run(['node','scripts/verify-owned-media.mjs',f'ws://127.0.0.1:{owner["ports"]["LIVEKIT_HOST_PORT"]}'],cwd=root,check=True)
finally:
    for server in servers:server.shutdown();server.server_close()
