"""Check archive provenance and bundled reference assets; do not execute ZIP content."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    client = Path(__file__).resolve().parents[1]
    manifest = json.loads((client / "tests/flint-parity/reference.json").read_text())
    if hashlib.sha256(args.archive.read_bytes()).hexdigest() != manifest["archive_sha256"]:
        parser.error("Archive differs from the user-supplied flint-gui.zip")
    checked = 0
    adapted = []
    with zipfile.ZipFile(args.archive) as archive:
        for name, digest in manifest["files"].items():
            if hashlib.sha256(archive.read("flint-gui/" + name)).hexdigest() != digest:
                parser.error(f"Reference entry differs: {name}")
            actual = client / name
            if not actual.is_file():
                parser.error(f"Missing reference asset: {name}")
            if hashlib.sha256(actual.read_bytes()).hexdigest() != digest:
                if name.endswith(".slint"):
                    adapted.append(name)
                else:
                    parser.error(f"Bundled asset differs: {name}")
            else:
                checked += 1
    print(json.dumps({"archive_sha256": manifest["archive_sha256"], "identical_files": checked, "adapter_and_renderer_ui": adapted}, indent=2))


if __name__ == "__main__":
    main()
