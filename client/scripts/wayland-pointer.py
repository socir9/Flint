"""Minimal virtual-pointer client for the owned headless Sway test only.

Wire requests follow wlr-virtual-pointer-unstable-v1 (version 1):
https://github.com/swaywm/wlr-protocols/blob/master/unstable/wlr-virtual-pointer-unstable-v1.xml
No host input device, uinput, elevated capability or third-party Python package.
"""
import os
from pathlib import Path
import socket
import struct
import sys
import time

assert Path("/run/orbitchat-isolated-display").is_file()
assert os.environ.get("ORBITCHAT_TEST_DISPLAY") == "isolated-wayland"
runtime = Path(os.environ["XDG_RUNTIME_DIR"]).resolve()
assert runtime.parent == Path("/tmp")
display = runtime / os.environ["WAYLAND_DISPLAY"]
assert display.parent == runtime
sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
sock.settimeout(5)
sock.connect(str(display))

def uint(*values):
    return struct.pack("=" + "I" * len(values), *values)

def string(value):
    data = value.encode() + b"\0"
    return uint(len(data)) + data + b"\0" * (-len(data) % 4)

def send(obj, opcode, data=b""):
    sock.sendall(uint(obj, ((len(data) + 8) << 16) | opcode) + data)

def receive(size):
    data = b""
    while len(data) < size:
        chunk = sock.recv(size - len(data))
        if not chunk:
            raise RuntimeError("Wayland connection closed")
        data += chunk
    return data

send(1, 1, uint(2))  # wl_display.get_registry
send(1, 0, uint(3))  # wl_display.sync
manager = None
while True:
    obj, header = struct.unpack("=II", receive(8))
    data = receive((header >> 16) - 8)
    opcode = header & 65535
    if obj == 1 and opcode == 0:
        raise RuntimeError("Wayland protocol error")
    if obj == 2 and opcode == 0:
        name, length = struct.unpack("=II", data[:8])
        interface = data[8:8 + length - 1].decode()
        if interface == "zwlr_virtual_pointer_manager_v1":
            manager = name
    if obj == 3:
        break
assert manager is not None, "Compositor must offer virtual pointers"
send(2, 0, uint(manager) + string("zwlr_virtual_pointer_manager_v1") + uint(1, 4))
send(4, 0, uint(0, 5))  # create pointer, default seat
time.sleep(.3)
for line in sys.stdin:
    x, y = map(int, line.split())
    assert 0 <= x < 1280 and 0 <= y < 800
    timestamp = int(time.monotonic() * 1000) & 0xffffffff
    send(5, 1, uint(timestamp, x, y, 1280, 800))
    send(5, 4)
    time.sleep(.1)
    for state in (1, 0):
        send(5, 2, uint(timestamp, 272, state))
        send(5, 4)
        time.sleep(.1)
send(5, 8)
sock.close()
