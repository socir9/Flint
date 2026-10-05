"""Apply only accepted per-file retirement decisions; preserve historical images/types."""
import argparse
import csv
import hashlib
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parents[3]
parser = argparse.ArgumentParser()
parser.add_argument('--map', type=Path, required=True)
parser.add_argument('--apply', action='store_true')
args = parser.parse_args()
rows = list(csv.DictReader(args.map.open(encoding='utf-8-sig')))
if args.apply and any(row['DECISION'] == 'PENDING' for row in rows):
    raise ValueError('Native acceptance is still pending; no retirement or relocation may begin')
actions = []
for row in rows:
    path = row['PATH']
    if not path.startswith('client/') or '#jobs.' in path:
        continue
    source = (root / path).resolve()
    if not source.is_relative_to(root.resolve() / 'client'):
        raise ValueError('Retirement path escaped client ownership')
    if row['DECISION'] == 'REMOVE':
        if row['SAFE_TO_DELETE'] != 'YES':
            raise ValueError('Unaccepted deletion decision')
        actions.append(('remove', source, None))
    elif row['DECISION'] == 'MOVE TO client/contracts/generated':
        actions.append(('move', source, root / 'client/contracts/generated' / source.name))
    elif row['DECISION'] == 'MOVE TO HISTORICAL ARCHIVE':
        relative = path.split('/baselines/', 1)[1]
        actions.append(('move', source, root / 'client/docs/verification/react-electron-baselines' / relative))
if not args.apply:
    print(f'Prepared {len(actions)} accepted file removals/byte-preserving relocations; nothing changed')
else:
    for action, source, destination in actions:
        if not source.is_file():
            raise ValueError(f'Expected original tracked source file: {source.relative_to(root)}')
        if action == 'remove':
            source.unlink()
        else:
            destination = destination.resolve()
            if not destination.is_relative_to(root.resolve() / 'client') or destination.exists():
                raise ValueError('Relocation destination is unsafe or already exists')
            destination.parent.mkdir(parents=True, exist_ok=True)
            digest = hashlib.sha256(source.read_bytes()).digest()
            shutil.copy2(source, destination)
            if hashlib.sha256(destination.read_bytes()).digest() != digest:
                raise ValueError('Historical/type relocation failed byte verification')
            source.unlink()
    # Empty directories are left intact. No recursive delete, cache cleanup,
    # ignored artifact mutation, branch/worktree deletion or history rewrite.
    print(f'Applied {len(actions)} accepted file decisions; historical images/types preserved')
