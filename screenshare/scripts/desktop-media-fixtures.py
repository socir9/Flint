"""Owned media acceptance: synthetic GPU video or private null-sink audio.

Never opens a host display, microphone or playback endpoint. Reuses the normal
headless runner; video requires Docker and an encoder, pulse a disposable Linux
environment with PulseAudio/libpulse/FFmpeg. Fixture credentials stay temporary.
"""
import argparse
import base64
import hashlib
import hmac
import ipaddress
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid

ROOT = Path(__file__).resolve().parents[2]
IMAGE = "livekit/livekit-server@sha256:483b8b7b5b0654f91f1e8bdc7b46fcd37fd9911612ecf627f97e3185a89825bd"


def check(args, environment, selector, integration=False):
    command = [sys.executable, str(ROOT / "screenshare/scripts/headless-checks.py"),
               "--target-dir", str(args.target_dir), "--evidence-dir", str(args.evidence_dir),
               args.name, "--", "cargo", "test", "--locked", "--manifest-path", "screenshare/Cargo.toml",
               "-p", "screenshare", *( ["--test", "screen_audio_isolation", selector] if integration else ["--lib", selector]),
               "--", "--ignored", "--nocapture"]
    subprocess.run(command, cwd=ROOT, env=environment, check=True, timeout=600)


def video(args):
    key = secrets.token_bytes(32)
    key_text = base64.urlsafe_b64encode(key).decode()

    def token(identity):
        def encode(value):
            return base64.urlsafe_b64encode(json.dumps(value, separators=(",", ":")).encode()).decode().rstrip("=")
        now = int(time.time())
        body = encode({"alg": "HS256", "typ": "JWT"}) + "." + encode({
            "iss": "owned-fixture", "sub": identity, "nbf": now - 10, "exp": now + 600,
            "video": {"roomJoin": True, "room": "flint-owned-stream", "canPublish": True, "canSubscribe": True}})
        signature = base64.urlsafe_b64encode(hmac.new(key_text.encode(), body.encode(), hashlib.sha256).digest()).decode().rstrip("=")
        return body + "." + signature

    address = args.media_ip
    if not address:
        # UDP connect selects a local route; no packet is sent to this reserved
        # documentation address. Loopback ICE is ignored by native WebRTC.
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as route:
            route.connect(("198.51.100.1", 9))
            address = route.getsockname()[0]
    parsed = ipaddress.ip_address(address)
    if parsed.version != 4 or not parsed.is_private or parsed.is_unspecified or parsed.is_loopback:
        raise ValueError("Specify a private IPv4 media interface with --media-ip")
    environment = os.environ.copy()
    environment.update(FLINT_OWNED_VIDEO_SENDER=token("owned-sender"),
                       FLINT_OWNED_VIDEO_RECEIVER=token("owned-receiver"), FLINT_OWNED_VIDEO_CODEC=args.codec)
    name = "flint-owned-stream-media-" + uuid.uuid4().hex[:12]
    with tempfile.TemporaryDirectory(prefix="flint-owned-sfu-") as directory:
        configuration = Path(directory) / "fixture.yaml"
        configuration.write_text(f"port: 17980\nrtc:\n  tcp_port: 17981\n  udp_port: 17982\n  node_ip: {address}\n  use_external_ip: false\nkeys:\n  owned-fixture: {key_text}\n")
        try:
            subprocess.run(["docker", "run", "-d", "--name", name,
                            "-p", "127.0.0.1:17980:17980", "-p", address + ":17981:17981",
                            "-p", address + ":17982:17982/udp", "-v", str(configuration) + ":/fixture.yaml:ro",
                            IMAGE, "--config", "/fixture.yaml"], check=True, stdout=subprocess.DEVNULL)
            time.sleep(2)
            if args.mode == "share-120":
                environment["SCREENSHARE_TEST_DISPOSABLE"] = "1"
                if args.fast_capture:
                    environment["FLINT_TEST_FAST_CAPTURE"] = "1"
                subprocess.run([
                    sys.executable, str(ROOT / "screenshare/scripts/headless-checks.py"),
                    "--target-dir", str(args.target_dir), "--evidence-dir", str(args.evidence_dir),
                    args.name, "--", "cargo", "test", "--locked", "--manifest-path", "screenshare/Cargo.toml",
                    "-p", "screenshare", "--features", "synthetic-media-tests", "--test", "share_120",
                    "--", "--ignored", "--nocapture",
                ], cwd=ROOT, env=environment, check=True, timeout=600)
            else:
                check(args, environment, "gpu_encoder::tests::hardware_frames_reach_a_real_receiver")
        finally:
            subprocess.run(["docker", "stop", "--time", "2", name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            subprocess.run(["docker", "rm", name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def pulse(args):
    children = []
    watcher_stop=threading.Event()
    watcher=None
    with tempfile.TemporaryDirectory(prefix="flint-owned-audio-", dir="/tmp") as directory:
        root = Path(directory)
        environment = os.environ.copy()
        environment.update(PULSE_SERVER="unix:" + str(root / "pulse.sock"), HOME=str(root), XDG_RUNTIME_DIR=str(root))
        configuration = root / "pulse.pa"
        configuration.write_text("load-module module-native-protocol-unix socket=" + str(root / "pulse.sock") +
                                 " auth-anonymous=1\nload-module module-null-sink sink_name=owned rate=48000 channels=2\nset-default-sink owned\n")
        try:
            with (root / "pulse.log").open("wb") as log:
                daemon = subprocess.Popen(["pulseaudio", "-n", "--daemonize=no", "--use-pid-file=no",
                                           "--exit-idle-time=-1", "--disable-shm", "--file=" + str(configuration)],
                                          env=environment, stdout=log, stderr=log)
                children.append(daemon)
                for _ in range(100):
                    if (root / "pulse.sock").exists():
                        break
                    if daemon.poll() is not None:
                        raise RuntimeError("Owned PulseAudio fixture could not start")
                    time.sleep(.05)
                for frequency, name in [(1000, "owned-game"), (440, "Flint"), (880, "Element")]:
                    generator = subprocess.Popen(["ffmpeg", "-nostdin", "-v", "error", "-re", "-f", "lavfi", "-i",
                                                  f"sine=frequency={frequency}:sample_rate=48000", "-ac", "2", "-f", "s16le", "pipe:1"],
                                                 env=environment, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
                    children.append(generator)
                    player = subprocess.Popen(["pacat", "--playback", "--raw", "--format=s16le", "--rate=48000",
                                               "--channels=2", "--latency-msec=20", "--property=application.name=" + name,
                                               "--property=application.process.binary=" + name], stdin=generator.stdout,
                                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=environment)
                    generator.stdout.close()
                    children.append(player)
                time.sleep(1)
                selector="private_call_tones_are_absent_from_application_capture"
                if args.mode=="pulse-failure":
                    selector="persistent_enumeration_failure_closes_the_audio_stream"
                    def stop_owned_daemon():
                        while not watcher_stop.wait(.02):
                            if (root / "stop-request").exists():
                                daemon.terminate()
                                return
                    watcher=threading.Thread(target=stop_owned_daemon,daemon=True)
                    watcher.start()
                check(args, environment, selector, integration=True)
        finally:
            watcher_stop.set()
            if watcher is not None:
                watcher.join(timeout=1)
            for child in reversed(children):
                if child.poll() is None:
                    child.terminate()
            for child in children:
                try:
                    child.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["video", "share-120", "pulse", "pulse-failure"])
    parser.add_argument("--target-dir", type=Path, required=True)
    parser.add_argument("--evidence-dir", type=Path, required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--codec", choices=["h264", "hevc", "av1"], default="av1")
    parser.add_argument("--media-ip")
    parser.add_argument("--fast-capture", action="store_true", help="Feed share-120 at 300 fps to exercise backpressure")
    arguments = parser.parse_args()
    os.environ["DISABLE_TELEMETRY"] = "1"
    (video if arguments.mode in ("video", "share-120") else pulse)(arguments)
