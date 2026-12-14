"""Two distinct native client processes, Windows + Linux, with generated PCM only.

Requires an owned disposable backend/SFU and prebuilt matching peers. SSH verifies
known_hosts; passwords are read without echo. All participant secrets use stdin.
Only aggregate PCM measurements and bounded client diagnostics are written.
"""
import argparse
import getpass
import json
import math
import os
from pathlib import Path
import queue
import select
import shlex
import socketserver
import subprocess
import sys
import threading
import time
import uuid


class Peer:
    def __init__(self, name, incoming, outgoing):
        self.name, self.incoming, self.outgoing = name, incoming, outgoing
        self.messages, self.sequence = queue.Queue(), 0
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        for line in self.incoming:
            try:
                message = json.loads(line)
                if isinstance(message, dict) and 'sequence' in message:
                    self.messages.put(message)
            except (ValueError, UnicodeError):
                pass  # SDK console text is not diagnostic evidence; never export it.
        self.messages.put(None)

    def call(self, op, timeout=35, **values):
        self.sequence += 1
        self.outgoing.write(json.dumps({'sequence': self.sequence, 'op': op, **values}) + '\n')
        self.outgoing.flush()
        reply = self.messages.get(timeout=timeout)
        if reply is None:
            raise RuntimeError(f'{self.name}: peer exited during {op}')
        if reply.get('sequence') != self.sequence:
            raise RuntimeError(f'{self.name}: control sequence mismatch')
        if not reply.get('ok'):
            code = reply.get('code', 'unknown')
            if not isinstance(code, str) or not code.replace('_', '').isalnum():
                code = 'invalid_error_code'
            raise RuntimeError(f'{self.name}: {op}: {code}')
        return reply['result']


def forward(transport, port):
    class Handler(socketserver.BaseRequestHandler):
        def handle(self):
            channel = transport.open_channel('direct-tcpip', ('127.0.0.1', port), self.client_address)
            if channel is None:
                return
            try:
                while True:
                    ready, _, _ = select.select([self.request, channel], [], [], 1)
                    if self.request in ready:
                        data = self.request.recv(65536)
                        if not data: break
                        channel.sendall(data)
                    if channel in ready:
                        data = channel.recv(65536)
                        if not data: break
                        self.request.sendall(data)
            finally:
                channel.close()
    class Server(socketserver.ThreadingTCPServer):
        daemon_threads = True
        allow_reuse_address = False
    server = Server(('127.0.0.1', port), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def measure(before, after, source):
    a, b = before['audio'][source], after['audio'][source]
    samples = b['samples'] - a['samples']
    return {'frames': b['frames'] - a['frames'], 'nonzero_frames': b['nonzero_frames'] - a['nonzero_frames'],
            'rms_s16': round(math.sqrt(max(0, b['energy'] - a['energy']) / max(1, samples)), 2),
            'frequency_hz': round((b['crossings'] - a['crossings']) * 48000 * b.get('channels',1) / max(1, samples), 2),
            'samples': samples}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--linux-host', required=True)
    parser.add_argument('--ssh-user', default='scr')
    parser.add_argument('--vendor', help='Optional existing Paramiko vendor directory')
    parser.add_argument('--linux-source', required=True)
    parser.add_argument('--linux-target', required=True)
    parser.add_argument('--linux-image', required=True)
    parser.add_argument('--windows-peer', required=True)
    parser.add_argument('--output', required=True)
    parser.add_argument('--api-port', type=int, default=38480)
    parser.add_argument('--media-port', type=int, default=38481)
    args = parser.parse_args()
    if sys.platform != 'win32':
        raise RuntimeError('Coordinator must launch the Windows peer natively on Windows')
    if args.vendor: sys.path.insert(0, args.vendor)
    import paramiko
    output = Path(args.output).resolve()
    output.mkdir(parents=True, exist_ok=False)
    nonce = uuid.uuid4().hex[:12]
    container = 'flint-audio-029-peer-' + nonce
    linux_profile = '/source/.cross-audio-' + nonce
    client = paramiko.SSHClient()
    known = subprocess.check_output(['ssh-keygen', '-F', args.linux_host, '-f', str(Path.home()/'.ssh/known_hosts')], text=True)
    for line in known.splitlines():
        if line and not line.startswith('#'):
            entry = paramiko.hostkeys.HostKeyEntry.from_line(line)
            client.get_host_keys().add(args.linux_host, entry.key.get_name(), entry.key)
    client.set_missing_host_key_policy(paramiko.RejectPolicy())
    password = getpass.getpass('SSH password: ')
    client.connect(args.linux_host, username=args.ssh_user, password=password,
                   allow_agent=False, look_for_keys=False, timeout=15)
    password = None
    tunnels, peers, child = [], [], None
    report = {'result': 'FAIL', 'phases': [], 'host_devices_used': False, 'raw_audio_saved': False,
              'windows_os': 'windows', 'linux_os': 'linux'}
    def progress(name, **values):
        item = {'phase': name, **values}
        report['phases'].append(item)
        print(json.dumps(item), flush=True)
    def wait_until(predicate, reason, timeout=18):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if predicate(): return
            time.sleep(.2)
        raise RuntimeError(reason)
    try:
        tunnels = [forward(client.get_transport(), port) for port in (args.api_port, args.media_port)]
        env = {**os.environ, 'DISABLE_TELEMETRY': '1', 'SCREENSHARE_TEST_DISPOSABLE': '1'}
        child = subprocess.Popen([args.windows_peer], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, text=True, encoding='utf-8', env=env,
                                 creationflags=subprocess.CREATE_NO_WINDOW)
        windows = Peer('windows', child.stdout, child.stdin)
        command = ['docker', 'run', '--rm', '-i', '--name', container, '--network', 'host',
                   '--label', 'orbitchat.task=cross-platform-audio-029',
                   '--label', 'com.centurylinklabs.watchtower.enable=false',
                   '-e', 'DISABLE_TELEMETRY=1', '-e', 'SCREENSHARE_TEST_DISPOSABLE=1',
                   '-v', args.linux_source+':/source', '-v', args.linux_target+':/build:ro',
                   args.linux_image, '/build/release/examples/cross-platform-audio']
        stdin, stdout, stderr = client.exec_command(shlex.join(command))
        # Drain stderr to avoid SSH channel backpressure, without persisting SDK text.
        threading.Thread(target=lambda: stderr.read(), daemon=True).start()
        linux = Peer('linux', stdout, stdin)
        peers = [windows, linux]
        credentials = 'Fixture!9_' + uuid.uuid4().hex
        def configure(peer, profile):
            return peer.call('configure', expected_os=peer.name, api=f'http://127.0.0.1:{args.api_port}/api/v1/',
                             media=f'ws://127.0.0.1:{args.media_port}/', profile=profile,
                             username='audio_'+peer.name+'_'+nonce, password=credentials)
        w = configure(windows, str(output/'windows-profile'))
        l = configure(linux, linux_profile)
        assert w['os']=='windows' and l['os']=='linux' and w['version']==l['version']
        progress('distinct_native_platforms', windows=w['os'], linux=l['os'], version=w['version'])
        request = windows.call('friend_request', peer=l['user_id'])
        linux.call('accept_friend', request=request['request_id'])
        conversation = windows.call('conversation', peer=l['user_id'])['conversation_id']
        credentials = None
        for iteration in (1, 2):
            call = str(uuid.uuid4())
            assert windows.call('call', action='start', conversation=conversation, call=call)['state']=='ringing'
            assert linux.call('call', action='accept', conversation=conversation, call=call)['state']=='accepted'
            for peer in peers:
                joined=peer.call('join', conversation=conversation, call=call)
                assert joined['generation']==iteration and joined['scoped_room']
            def audible():
                for peer in peers:
                    snapshot=peer.call('snapshot')
                    if not snapshot['connected']: return False
                    for source in ('microphone','screen_audio'):
                        if snapshot['audio'].get(source,{}).get('nonzero_frames',0)<30:return False
                return True
            wait_until(audible, 'Bidirectional decoded PCM did not arrive')
            before={peer.name:peer.call('snapshot') for peer in peers}
            time.sleep(1.2)
            for peer, remote in ((windows,l),(linux,w)):
                after=peer.call('snapshot')
                for source, frequency in [('microphone',remote['voice_hz']),('screen_audio',remote['screen_hz'])]:
                    measurement=measure(before[peer.name],after,source)
                    assert measurement['nonzero_frames']>=30 and measurement['rms_s16']>300, 'Missing decoded signal energy'
                    assert abs(measurement['frequency_hz']-frequency)<frequency*.15, 'Received waveform differs from remote synthetic source'
                    progress('decoded_remote_pcm', iteration=iteration, receiver=peer.name, source=source,
                             expected_hz=frequency, **measurement)
            if iteration==1:
                for sender, receiver in ((windows,linux),(linux,windows)):
                    sender.call('mute', muted=True)
                    wait_until(lambda:receiver.call('snapshot')['audio']['microphone']['publisher_muted'], 'Remote microphone mute state missing')
                    time.sleep(.8)
                    a=receiver.call('snapshot');time.sleep(1);b=receiver.call('snapshot')
                    quiet, screen = measure(a,b,'microphone'), measure(a,b,'screen_audio')
                    assert quiet['nonzero_frames']==0, 'Muted microphone still transmitted nonzero PCM'
                    assert screen['nonzero_frames']>=30 and screen['rms_s16']>300, 'Microphone mute interrupted screen audio'
                    progress('ui_thread_microphone_mute', sender=sender.name, receiver=receiver.name,
                             microphone=quiet, screen_audio=screen)
                    sender.call('mute', muted=False)
                    wait_until(lambda:not receiver.call('snapshot')['audio']['microphone']['publisher_muted'], 'Microphone unmute missing')
                    a=receiver.call('snapshot')
                    wait_until(lambda:receiver.call('snapshot')['audio']['microphone']['nonzero_frames']-a['audio']['microphone']['nonzero_frames']>=30, 'Unmute did not resume PCM')
                for receiver in peers:
                    receiver.call('receive', screen=0, voice=1)
                    state=receiver.call('snapshot')['audio']
                    assert not state['screen_audio']['enabled'] and state['microphone']['enabled']
                    receiver.call('receive', screen=1, voice=0)
                    state=receiver.call('snapshot')['audio']
                    assert state['screen_audio']['enabled'] and not state['microphone']['enabled']
                    receiver.call('receive', screen=1, voice=1)
                    progress('independent_receive_gates', receiver=receiver.name)
            for peer in peers: peer.call('disconnect')
            closed={peer.name:peer.call('snapshot') for peer in peers}
            time.sleep(.6)
            for peer in peers:
                final=peer.call('snapshot')
                assert not final['connected'] and final['audio']==closed[peer.name]['audio'], 'Stale audio continued after close'
            wait_until(lambda:windows.call('call_state',call=call)['state']=='ended', 'Actual LiveKit room_finished did not end the call', timeout=25)
            progress('room_finished_and_closed_streams', iteration=iteration)
        report['result']='PASS'
    except Exception as error:
        report['error']=str(error) if isinstance(error,(RuntimeError,AssertionError)) else type(error).__name__
        progress('failed', reason=report['error'])
    finally:
        # Only the feature-gated process's bounded, typed diagnostics are exported.
        for name, folder in [('windows',output/'windows-profile'/'diagnostics')]:
            for file in folder.glob('events*.jsonl'):
                (output/(name+'-'+file.name)).write_bytes(file.read_bytes())
        try:
            command=['docker','exec',container,'cat',linux_profile+'/diagnostics/events.jsonl']
            _,stdout,_=client.exec_command(shlex.join(command))
            data=stdout.read()
            if stdout.channel.recv_exit_status()==0:(output/'linux-events.jsonl').write_bytes(data)
        except Exception:pass
        for peer in peers:
            try:peer.call('quit',timeout=5)
            except Exception:pass
        if child:
            try:child.wait(timeout=5)
            except subprocess.TimeoutExpired:child.kill();child.wait()
        try:
            _,stdout,_=client.exec_command(shlex.join(['docker','stop','-t','2',container]))
            stdout.channel.recv_exit_status()
        except Exception:pass
        for tunnel in tunnels:tunnel.shutdown();tunnel.server_close()
        client.close()
        (output/'result.json').write_text(json.dumps(report,indent=2)+'\n')
        print(json.dumps({'result':report['result'],'phases':len(report['phases']),'report':str(output/'result.json')}),flush=True)
    return 0 if report['result']=='PASS' else 1


if __name__=='__main__':sys.exit(main())
