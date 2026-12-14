"""Check archive provenance and bundled reference assets; do not execute ZIP content."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile


def check_source_manifest(path):
    """Verify newer handoffs without replacing the historical UI provenance."""
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        if len(names) != len(set(names)):
            raise ValueError("Duplicate archive entry")
        hashes = {}
        for line in archive.read("flint-gui/SOURCE-MANIFEST.sha256").decode("utf-8").splitlines():
            digest, name = line.split(maxsplit=1)
            name = name.lstrip("*")
            parts = Path(name.replace("\\", "/")).parts
            if len(digest) != 64 or any(c not in "0123456789abcdefABCDEF" for c in digest) or ".." in parts or name.startswith(("/", "\\")) or ":" in name:
                raise ValueError("Invalid source manifest entry")
            if name in hashes:
                raise ValueError("Duplicate source manifest entry")
            hashes[name] = digest.lower()
            if hashlib.sha256(archive.read("flint-gui/" + name)).hexdigest() != digest.lower():
                raise ValueError(f"Manifest mismatch: {name}")
        files = {name.removeprefix("flint-gui/") for name in names if not name.endswith("/")}
        if files != set(hashes) | {"SOURCE-MANIFEST.sha256"}:
            raise ValueError("Archive contains unlisted or missing source files")
    print(json.dumps({"archive_sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "verified_files": len(hashes), "result": "PASS"}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--manifest-only", action="store_true", help="Check the complete supplied source manifest without historical asset parity")
    args = parser.parse_args()
    if args.manifest_only:
        check_source_manifest(args.archive)
        return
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
