"""Repack native bytes after isolated Authenticode verification in Windows CI.

This helper checks the owned-file inventory, not cryptographic signatures. The
credential-free workflow verifies Authenticode before and after this operation.
It never builds or executes the payload and never replaces an existing output.
"""
import argparse
import hashlib
import json
import re
import stat
import zipfile
from pathlib import Path

EXES = ("orbitchat.exe", "orbitchat-update.exe")
MAX_BYTES = 2 * 1024**3
RESERVED = re.compile(r"^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\.|$)", re.I)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def valid_path(name):
    if not isinstance(name, str) or not name or len(name) > 240:
        return False
    return all(
        part not in ("", ".", "..")
        and not part.endswith((".", " "))
        and not RESERVED.match(part)
        and not re.search(r'[\x00-\x1f\\:*?"<>|]', part)
        for part in name.split("/")
    )


def load_payload(unsigned):
    files, names = {}, set()
    with zipfile.ZipFile(unsigned) as archive:
        infos = archive.infolist()
        if len(infos) > 10000 or sum(info.file_size for info in infos) > MAX_BYTES:
            raise ValueError("Native archive bounds exceeded")
        for info in infos:
            # The native package has only files; ambiguous directory entries fail closed.
            if (not valid_path(info.filename) or info.filename.casefold() in names
                    or info.is_dir() or stat.S_ISLNK(info.external_attr >> 16)):
                raise ValueError("Unsafe archive namespace")
            names.add(info.filename.casefold())
            files[info.filename] = archive.read(info)
    for name in names:
        if any("/".join(name.split("/")[:i]) in names for i in range(1, len(name.split("/")))):
            raise ValueError("File and directory namespace overlap")
    if "native-install.json" not in files or not set(EXES).issubset(files):
        raise ValueError("Native inventory or executable missing")
    inventory = json.loads(files["native-install.json"])
    if (not isinstance(inventory, dict) or type(inventory.get("schema")) is not int
            or inventory["schema"] != 1 or inventory.get("runtime") != "Rust"
            or inventory.get("name") != "OrbitChat"
            or not isinstance(inventory.get("version"), str) or not inventory["version"]
            or not isinstance(inventory.get("files"), list)):
        raise ValueError("Wrong native inventory")
    listed = {}
    for item in inventory["files"]:
        if not isinstance(item, dict):
            raise ValueError("Invalid inventory entry")
        name = item.get("path")
        if (not valid_path(name) or name in listed or type(item.get("size")) is not int
                or item["size"] < 0 or type(item.get("executable")) is not bool
                or not isinstance(item.get("sha256"), str)
                or not re.fullmatch(r"[a-fA-F0-9]{64}", item["sha256"])):
            raise ValueError("Invalid inventory entry")
        listed[name] = item
    if set(listed) != set(files) - {"native-install.json"}:
        raise ValueError("Owned-file set mismatch")
    for name, item in listed.items():
        if item["size"] != len(files[name]) or item["sha256"].lower() != digest(files[name]):
            raise ValueError("Unsigned file integrity mismatch")
    return files, inventory, listed


def repack(unsigned, signed, output):
    if output.exists():
        raise ValueError("Historical output must not be overwritten")
    files, inventory, listed = load_payload(unsigned)
    replacements = list(signed.iterdir())
    if {item.name for item in replacements} != set(EXES) or any(
        not item.is_file() or item.is_symlink() for item in replacements
    ):
        raise ValueError("Signed input must contain only the two native executables")
    for name in EXES:
        data = (signed / name).read_bytes()
        if not data.startswith(b"MZ") or len(data) > MAX_BYTES:
            raise ValueError("Signed replacement is not a bounded PE executable")
        files[name] = data
    if sum(map(len, files.values())) > MAX_BYTES:
        raise ValueError("Final native archive bounds exceeded")
    for name, item in listed.items():
        item["size"] = len(files[name])
        item["sha256"] = digest(files[name])
    inventory["files"] = [listed[name] for name in sorted(listed)]
    files["native-install.json"] = (json.dumps(inventory, indent=2) + "\n").encode()
    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "x", zipfile.ZIP_DEFLATED) as archive:
        for name in sorted(files):
            archive.writestr(name, files[name])
    with zipfile.ZipFile(output) as archive:
        if set(archive.namelist()) != set(files) or archive.testzip() is not None:
            raise ValueError("Final ZIP verification failed")
        for name, item in listed.items():
            data = archive.read(name)
            if len(data) != item["size"] or digest(data) != item["sha256"]:
                raise ValueError("Final owned file mismatch")
    return digest(output.read_bytes())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--unsigned", type=Path, required=True)
    parser.add_argument("--signed", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    checksum_file = args.output.with_name("SHA256SUMS.txt")
    if checksum_file.exists():
        raise ValueError("Historical checksums must not be overwritten")
    checksum = repack(args.unsigned, args.signed, args.output)
    with checksum_file.open("x", encoding="utf-8", newline="\n") as stream:
        stream.write(f"{checksum}  {args.output.name}\n")
    print("PASS: native replacements repacked; owned inventory and ZIP bytes verified")


if __name__ == "__main__":
    main()
