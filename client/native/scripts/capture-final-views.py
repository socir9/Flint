"""Capture compiled Slint views. Generation is not visual inspection."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser()
parser.add_argument('--binary', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=False)
head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
checks = []
for scene in ['login', 'chat', 'profile', 'settings', 'chat-dark', 'image', 'video', 'audio', 'calls', 'notifications', 'settings-about']:
    for width, height in [(800, 600), (1280, 800), (1920, 1080)]:
        path = args.output / f'{scene}-{width}x{height}.png'
        command = [str(args.binary.resolve()), '--snapshot', str(path.resolve()), str(width), str(height), scene]
        result = subprocess.run(command, check=False)
        checks.append({'command': command, 'exit_code': result.returncode, 'path': str(path),
                       'sha256': hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else None})
        (args.output / 'manifest.json').write_text(json.dumps({'source': 'local-process', 'head': head, 'checks': checks,
            'inspection': 'NOT RUN — each actual PNG must be opened and reviewed separately'}, indent=2), encoding='utf-8')
        if result.returncode:
            raise SystemExit(result.returncode)
