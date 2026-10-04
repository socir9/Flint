"""Headless Rust acceptance inside the owned API network namespace, no host devices."""
import argparse,json,os,selectors,socket,socketserver,subprocess,threading
from pathlib import Path
root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser();parser.add_argument('--owner',default=str(root/'artifacts/backend-test/owner.json'));parser.add_argument('--binary');args=parser.parse_args()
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
    config=owner_path.with_name('linux-owner.json');config.write_text(json.dumps(owner),encoding='utf-8')
    binary=Path(args.binary) if args.binary else Path(os.environ['CARGO_TARGET_DIR'])/'release/orbitchat'
    for action in ['--verify-api','--verify-live-ui']:
        subprocess.run([str(binary),action,str(config)],cwd=root,check=True)
finally:
    for server in servers:server.shutdown();server.server_close()
