"""Stage only native packages, sanitized process manifests and synthetic reports."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil

parser = argparse.ArgumentParser()
parser.add_argument("platform", choices=["windows", "arch"])
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
required = (["windows-rust.json", "windows-rust-package.json", "windows-rust-portable.json", "windows-rust-api.json"]
            if args.platform == "windows" else ["arch-platform.json"])
output = root / "artifacts/ci-upload" / args.platform
output.mkdir(parents=True, exist_ok=True)
for name in required:
    source = root / "artifacts/evidence" / name
    record = json.loads(source.read_text())
    assert record["exitCode"] == 0 and record["result"] == "PASS", "Incomplete native process evidence"
    shutil.copy2(source, output / name)
pattern = "*native-runtime*.zip" if args.platform == "windows" else "*-2-x86_64.pkg.tar.zst"
packages = list((root / "artifacts/distribution" / args.platform).glob(pattern))
assert len(packages) == 1 and packages[0].stat().st_size > 0, "Missing/ambiguous native package"
package = packages[0]
shutil.copy2(package, output / package.name)
digest = hashlib.sha256(package.read_bytes()).hexdigest()
(output / "SHA256SUMS.txt").write_text(digest + "  " + package.name + "\n", encoding="utf-8")
for name in (["verification.json", "portable-verification.json"] if args.platform == "windows"
             else ["arch-verification.json", "arch-wgpu-software.png"]):
    shutil.copy2(root / "artifacts" / name, output / name)
print(json.dumps({"package": package.name, "sha256": digest, "bytes": package.stat().st_size,
                  "process_manifests": required, "publication": "not yet uploaded"}))
