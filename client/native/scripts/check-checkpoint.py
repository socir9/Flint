"""Verify the allowlisted source checkpoint against the untouched original checkout."""
import hashlib
import json
from pathlib import Path
import sys

source_root = Path(sys.argv[1]).resolve()
checkpoint_root = Path(sys.argv[2]).resolve()
manifest = json.loads((checkpoint_root / "source-manifest.json").read_text(encoding="utf-8-sig"))
for entry in manifest:
    relative = Path(entry["path"])
    if relative.is_absolute() or ".." in relative.parts or relative.parts[0] != "client":
        raise SystemExit("Unexpected checkpoint source path")
    original = source_root / relative
    saved = checkpoint_root / relative
    assert hashlib.sha256(original.read_bytes()).hexdigest() == entry["sha256"], "Original source changed"
    assert hashlib.sha256(saved.read_bytes()).hexdigest() == entry["sha256"], "Checkpoint source changed"
print(f"PASS: {len(manifest)} original source files and checkpoint copies match")
