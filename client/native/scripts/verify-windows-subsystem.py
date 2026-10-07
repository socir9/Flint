"""Verify the actual release PE roles without executing either image."""
import argparse
import json
from pathlib import Path
import struct


def subsystem(path):
    data = path.read_bytes()
    if len(data) < 64 or data[:2] != b"MZ":
        raise ValueError("Expected a PE executable")
    offset = struct.unpack_from("<I", data, 0x3C)[0]
    if offset + 94 > len(data) or data[offset:offset + 4] != b"PE\0\0":
        raise ValueError("Invalid PE header")
    optional_size = struct.unpack_from("<H", data, offset + 20)[0]
    if optional_size < 70 or offset + 24 + optional_size > len(data):
        raise ValueError("Invalid PE optional header")
    if struct.unpack_from("<H", data, offset + 24)[0] != 0x20B:
        raise ValueError("Expected the Windows x64 release")
    return struct.unpack_from("<H", data, offset + 24 + 68)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("application", type=Path)
    parser.add_argument("helper", type=Path)
    args = parser.parse_args()
    actual = {"application": subsystem(args.application), "helper": subsystem(args.helper)}
    print(json.dumps(actual))
    if actual != {"application": 2, "helper": 3}:
        raise SystemExit("Release app must use Windows GUI; protocol helper must retain Console")
    print("PASS: app uses GUI subsystem, helper retains console diagnostics")


if __name__ == "__main__":
    main()
