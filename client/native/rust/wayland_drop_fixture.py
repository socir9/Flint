"""Owned socket-only Wayland protocol fixture. Never connects to a desktop.

Models only the compositor/seat/data-device requests needed by the Rust test.
Real SCM_RIGHTS transfers prove the URI-list reaches the guest queue's receiver.
"""
import array
import json
import os
import socket
import struct
import sys


def integer(value):
    return struct.pack("=I", value)


def string(value):
    data = value.encode() + b"\0"
    return integer(len(data)) + data + b"\0" * (-len(data) % 4)


def read_string(data, position):
    length = struct.unpack_from("=I", data, position)[0]
    position += 4
    value = data[position:position + length - 1].decode()
    return value, position + (length + 3) // 4 * 4


def main():
    path, scenario = sys.argv[1:]
    listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    listener.bind(path)
    os.chmod(path, 0o600)
    listener.listen(1)
    listener.settimeout(10)
    print("READY", flush=True)
    client, _ = listener.accept()
    client.settimeout(10)
    objects = {1: "wl_display"}
    pending_fds = []
    buffer = b""
    surface = device = None
    # libwayland requires newly allocated server IDs to grow from SERVER_ID_START.
    offer = 0xFF000000
    accepted = copied = dropped = received = finished = destroyed = False

    def event_bytes(obj, opcode, payload=b""):
        return integer(obj) + integer(((8 + len(payload)) << 16) | opcode) + payload

    def event(obj, opcode, payload=b""):
        client.sendall(event_bytes(obj, opcode, payload))

    try:
        while True:
            data, ancillary, _, _ = client.recvmsg(65536, socket.CMSG_SPACE(16 * 4))
            for level, kind, value in ancillary:
                if level == socket.SOL_SOCKET and kind == socket.SCM_RIGHTS:
                    descriptors = array.array("i")
                    descriptors.frombytes(value[:len(value) - len(value) % descriptors.itemsize])
                    pending_fds.extend(descriptors)
            if not data:
                break
            buffer += data
            while len(buffer) >= 8:
                obj, header = struct.unpack_from("=II", buffer)
                size, opcode = header >> 16, header & 0xFFFF
                assert size >= 8 and size % 4 == 0
                if len(buffer) < size:
                    break
                payload, buffer = buffer[8:size], buffer[size:]
                interface = objects[obj]
                if interface == "wl_display" and opcode == 0:
                    callback = struct.unpack_from("=I", payload)[0]
                    # The final roundtrip may immediately close the display.
                    # Queue done and delete_id together so the owner cannot
                    # finish on done while a second send is still pending.
                    client.sendall(event_bytes(callback, 0, integer(1))
                                   + event_bytes(1, 1, integer(callback)))
                elif interface == "wl_display" and opcode == 1:
                    registry = struct.unpack_from("=I", payload)[0]
                    objects[registry] = "wl_registry"
                    for name, global_interface, version in [(1, "wl_data_device_manager", 3), (2, "wl_seat", 5), (3, "wl_compositor", 4)]:
                        event(registry, 0, integer(name) + string(global_interface) + integer(version))
                elif interface == "wl_registry" and opcode == 0:
                    global_interface, position = read_string(payload, 4)
                    _, new_id = struct.unpack_from("=II", payload, position)
                    objects[new_id] = global_interface
                elif interface == "wl_compositor" and opcode == 0:
                    surface = struct.unpack_from("=I", payload)[0]
                    objects[surface] = "wl_surface"
                elif interface == "wl_data_device_manager" and opcode == 1:
                    device = struct.unpack_from("=I", payload)[0]
                    objects[device] = "wl_data_device"
                    assert surface is not None
                    objects[offer] = "wl_data_offer"
                    event(device, 0, integer(offer))
                    event(offer, 0, string("text/uri-list"))
                    event(offer, 1, integer(1))  # source supports copy
                    event(device, 1, integer(42) + integer(surface) + integer(0) + integer(0) + integer(offer))
                elif interface == "wl_data_offer" and opcode == 0:
                    mime, _ = read_string(payload, 4)
                    accepted = mime == "text/uri-list"
                elif interface == "wl_data_offer" and opcode == 4:
                    actions, preferred = struct.unpack_from("=II", payload)
                    copied = actions == preferred == 1
                    event(offer, 2, integer(1 if copied else 0))
                elif interface == "wl_data_offer" and opcode == 1:
                    mime, _ = read_string(payload, 0)
                    assert mime == "text/uri-list" and pending_fds
                    descriptor = pending_fds.pop(0)
                    try:
                        os.write(descriptor, b"# real Wayland fd transfer\r\nfile:///tmp/OrbitChat%20fixture.mp4\r\n")
                    except BrokenPipeError:
                        assert scenario == "switch"
                    finally:
                        os.close(descriptor)
                    received = True
                elif interface == "wl_data_offer" and opcode == 3:
                    assert copied and accepted and received and scenario == "deliver"
                    finished = True
                elif interface == "wl_data_offer" and opcode == 2:
                    destroyed = True
                # seat.release, data_device.release and surface.destroy need no reply.
                if accepted and copied and not dropped:
                    event(device, 4)
                    dropped = True
        assert accepted and copied and dropped and received and destroyed
        assert finished == (scenario == "deliver")
        print(json.dumps({"protocol": "PASS", "scenario": scenario, "received_fd": received, "finish": finished}), flush=True)
    finally:
        for descriptor in pending_fds:
            os.close(descriptor)
        client.close()
        listener.close()
        os.unlink(path)


if __name__ == "__main__":
    main()
