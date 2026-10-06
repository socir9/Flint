"""Diagnose normal native TLS with an existing explicitly labelled fixture build."""
import importlib.util
import json
import os
from pathlib import Path
import ssl
import subprocess
import sys
import tempfile
import threading
from urllib.parse import urlparse

source_file = Path(__file__).with_name('actual-update-e2e.py')
spec = importlib.util.spec_from_file_location('actual_update_fixture', source_file)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
public = json.loads(Path(sys.argv[1]).read_text())['public_trust']
source = urlparse(public['source'])
assert source.scheme == 'https' and source.hostname == 'localhost' and source.path == '/native/'
with tempfile.TemporaryDirectory(prefix='orbichat-native-tls-probe-') as name:
    root = Path(name)
    cert, key, ca = fixture.tls_material(root)
    fixture.Feed.objects = {'/native/native-update-manifest.json': b'{"keyId":"fixture-key","payload":{},"signature":"AAAA"}'}
    server = fixture.http.server.ThreadingHTTPServer(('127.0.0.1', source.port), fixture.Feed)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    result = subprocess.run([sys.argv[2], 'check', str(root / 'updates'), '0.1.0'], capture_output=True, text=True,
                            env={**os.environ, 'SSL_CERT_FILE':str(ca), 'DISABLE_TELEMETRY':'1'})
    print(json.dumps({'exit_code':result.returncode,'stdout':result.stdout,'stderr':result.stderr,'requests':fixture.Feed.requests}))
    server.shutdown()
    server.server_close()
    assert fixture.Feed.requests and 'network' not in result.stderr, 'Native TLS failed before signed metadata verification'
