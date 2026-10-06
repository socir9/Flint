"""Inspect complete native package namespaces; never infer runtime from a successful upload."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess
import tarfile
import tempfile
import zipfile


def audit_names(names):
    forbidden = []
    for name in names:
        path = PurePosixPath(name.lower())
        if path.suffix in {'.js', '.mjs', '.cjs', '.html', '.htm', '.asar', '.node'} or any(
            part in {'electron', 'react', 'react-dom', 'vite', 'node_modules', 'chromium', 'node', 'node.exe', 'libnode.dll'}
            for part in path.parts
        ):
            forbidden.append(name)
    if forbidden:
        raise ValueError('Legacy runtime payload: ' + ', '.join(forbidden))


def audit(package):
    if package.suffix == '.zip':
        with zipfile.ZipFile(package) as archive:
            if archive.testzip():
                raise ValueError('Package CRC failure')
            names = [item.filename for item in archive.infolist() if not item.is_dir()]
    else:
        # Python 3.12 does not transparently read zstd tar files.
        with tempfile.TemporaryFile() as unpacked:
            subprocess.run(['zstd', '-dc', str(package)], stdout=unpacked, check=True)
            unpacked.seek(0)
            with tarfile.open(fileobj=unpacked, mode='r:') as archive:
                names = [item.name for item in archive.getmembers() if item.isfile()]
    audit_names(names)
    required = 'orbitchat.exe' if package.suffix == '.zip' else 'usr/bin/orbitchat-rust'
    if required not in names:
        raise ValueError('Canonical native executable is absent')
    return {'source': 'local-process', 'package': str(package), 'sha256': hashlib.sha256(package.read_bytes()).hexdigest(),
            'files': len(names), 'legacy_payloads': [], 'runtime': 'Rust/Slint',
            'limits': 'Namespace/CRC audit. Rust API/realtime/GStreamer/libwebrtc source and actual playback tests establish media implementation; this is not binary decompilation.'}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('package', type=Path)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    report = audit(args.package)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2), encoding='utf-8')
    print(json.dumps(report))
