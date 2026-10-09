"""Select one exact current package from its producer's checksum receipt."""
import hashlib
from pathlib import Path
import re


def file_digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def current_package(directory, platform):
    directory = Path(directory)
    lines = (directory / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines()
    if len(lines) != 1:
        raise ValueError("Expected exactly one current producer receipt")
    match = re.fullmatch(r"([a-f0-9]{64})\s+([A-Za-z0-9_.+-]+)", lines[0])
    if not match:
        raise ValueError("Invalid package receipt; paths and ambiguous entries are forbidden")
    digest, name = match.groups()
    if platform not in {"windows", "arch"}:
        raise ValueError("Unsupported package platform")
    pattern = (r"OrbitChat-Rust-[A-Za-z0-9.+-]+-native-runtime-windows-x86_64\.zip" if platform == "windows" else
               r"orbitchat-rust-[A-Za-z0-9.+-]+-x86_64\.pkg\.tar\.zst")
    if not re.fullmatch(pattern, name):
        raise ValueError("Package receipt does not match the requested platform")
    package = directory / name
    if package.is_symlink() or not package.is_file() or not package.stat().st_size:
        raise ValueError("Current package must be a nonempty regular file")
    if file_digest(package) != digest:
        raise ValueError("Current producer package digest differs from its receipt")
    return package
