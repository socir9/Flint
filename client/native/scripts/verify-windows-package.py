"""Verify zip integrity, DLL dependencies, and the extracted native executable."""
from pathlib import Path
import os
import struct
import subprocess
import tempfile
import zipfile

root = Path(__file__).resolve().parents[1]
archive_path = root / "artifacts/distribution/windows/OrbitChat-Rust-0.1.0-windows-x86_64.zip"
with zipfile.ZipFile(archive_path) as archive:
    assert archive.testzip() is None, "Package archive is corrupt"
    assert "orbitchat.exe" in archive.namelist()
    assert "licenses/inventory.json" in archive.namelist()
    assert not any(name.endswith((".js", ".mjs")) for name in archive.namelist())
    image = archive.read("orbitchat.exe")
    pe = struct.unpack_from("<I", image, 0x3c)[0]
    assert image[pe:pe+4] == b"PE\0\0"
    count = struct.unpack_from("<H", image, pe+6)[0]
    optional_size = struct.unpack_from("<H", image, pe+20)[0]
    optional = pe+24
    assert struct.unpack_from("<H", image, optional)[0] == 0x20b, "Expected x86_64 PE"
    import_rva = struct.unpack_from("<I", image, optional+112+8)[0]
    sections = []
    for index in range(count):
        section = optional+optional_size+index*40
        virtual_size, address, raw_size, raw = struct.unpack_from("<IIII", image, section+8)
        sections.append((address, max(virtual_size, raw_size), raw))
    def offset(address):
        for start, length, raw in sections:
            if start <= address < start+length:
                return raw+address-start
        raise ValueError("Invalid PE address")
    imports = []
    position = offset(import_rva)
    while any(struct.unpack_from("<IIIII", image, position)):
        address = struct.unpack_from("<I", image, position+12)[0]
        start = offset(address)
        imports.append(image[start:image.index(0, start)].decode("ascii"))
        position += 20
    assert not any(name.lower().startswith(("vcruntime", "msvcp")) for name in imports), "Portable build requires unbundled Visual C++ runtime"
    with tempfile.TemporaryDirectory(prefix="orbitchat-portable-test-") as directory:
        destination = Path(directory).resolve()
        assert destination.parent == Path(tempfile.gettempdir()).resolve()
        archive.extract("orbitchat.exe", destination)
        environment = os.environ.copy()
        environment["DISABLE_TELEMETRY"] = "1"
        subprocess.run([str(destination / "orbitchat.exe"), "--verify-ui"], env=environment, check=True)
print("PASS: zip integrity, embedded licenses, static VC runtime and extracted native UI")
