#!/usr/bin/python3
"""Refresh Flint LiveKit's runtime ICE mapping only after stable DDNS drift."""

import argparse
import datetime as dt
import fcntl
import hashlib
import http.client
import ipaddress
import json
import os
import socket
import subprocess
import sys
import time
from pathlib import Path

HOST = "ghostdrive.zapto.org"
CONTAINER = "orbitchat-production-livekit-1"
BASE = Path(__file__).resolve().parent
STATE = BASE / "ddns-state.json"


def docker(*args, timeout=12):
    return subprocess.check_output(
        ["/usr/bin/docker", *args], stderr=subprocess.STDOUT, timeout=timeout, text=True
    )


def digest(s):
    return hashlib.sha256(s.encode()).hexdigest()


def resolve():
    ips = {
        it[4][0]
        for it in socket.getaddrinfo(HOST, 9447, socket.AF_INET, socket.SOCK_STREAM)
    }
    if len(ips) != 1 or not ipaddress.ip_address(next(iter(ips))).is_global:
        raise ValueError("DDNS unavailable or ambiguous")
    return digest(next(iter(ips)))


def live():
    raw = json.loads(docker("inspect", CONTAINER))[0]
    labels = raw["Config"]["Labels"]
    if (
        labels["com.docker.compose.project"] != "orbitchat-production"
        or labels["com.docker.compose.service"] != "livekit"
        or raw["State"]["Health"]["Status"] != "healthy"
    ):
        raise ValueError("unexpected service")
    return raw["State"]["StartedAt"]


def address(start):
    until = dt.datetime.fromisoformat(start) + dt.timedelta(seconds=75)
    data = docker("logs", "--since", start, "--until", until.isoformat(), CONTAINER)
    for line in reversed(data.splitlines()):
        if "starting LiveKit server" in line and "{" in line:
            node = json.loads(line[line.index("{") :])["nodeIP"]
            return digest(str(ipaddress.IPv4Address(node)))
    raise ValueError("missing current startup record")


def idle():
    probe = """import asyncio
from livekit import api
from orbitchat.config import get_settings
async def check():
 s=get_settings()
 if str(s.livekit_public_url).rstrip('/')!='wss://ghostdrive.zapto.org:9447': return
 async with api.LiveKitAPI(str(s.livekit_url),s.livekit_api_key,s.livekit_api_secret.get_secret_value()) as c:
  rooms=(await c.room.list_rooms(api.ListRoomsRequest())).rooms
  print('idle' if not any(r.num_participants for r in rooms) else 'busy')
asyncio.run(check())"""
    active = docker(
        "exec",
        "orbitchat-production-postgres-1",
        "sh",
        "-c",
        'exec psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atv ON_ERROR_STOP=1 -c "$1"',
        "probe",
        "select count(*) from direct_calls where state in ('ringing','accepted') and expires_at>now()",
    )
    return (
        active.strip() == "0"
        and docker("exec", "orbitchat-production-api-1", "python", "-c", probe).strip()
        == "idle"
    )


def persist(state):
    tmp = STATE.with_suffix(".tmp")
    tmp.write_text(json.dumps(state))
    os.replace(tmp, STATE)


def check_endpoint():
    connection = http.client.HTTPSConnection(HOST, 9447, timeout=6)
    try:
        connection.request("GET", "/")
        if connection.getresponse().status != 200:
            raise ValueError("DDNS endpoint unavailable")
    finally:
        connection.close()


def main(apply=False):
    os.umask(0o077)
    with (BASE / "ddns.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        state = json.loads(STATE.read_text()) if STATE.exists() else {}
        with_lock(state, apply)


def with_lock(state, apply):
    started = live()
    target = resolve()
    if state.get("started") != started:
        state.update(started=started, advertised=address(started))
    if not apply:
        print("aligned" if target == state["advertised"] else "mismatch", HOST)
        return
    if target == state["advertised"]:
        if (
            state.get("pending")
            or not STATE.exists()
            or state.get("verified") != started
        ):
            state.update(pending=None, verified=started)
            persist(state)
        print("aligned", HOST)
        return
    now = time.time()
    if state.get("pending") != target:
        state.update(pending=target, first=now)
        persist(state)
    if now - state["first"] < 30:
        print("mismatch; awaiting confirmation", HOST)
        return
    if now - state.get("attempt", 0) < 1800:
        print("mismatch; cooldown")
        return
    check_endpoint()
    if not idle() or live() != started or resolve() != target:
        print("deferred; call active or state changed")
        return
    state.update(attempt=now)
    persist(state)
    print("confirmed DDNS change, refreshing idle LiveKit", flush=True)
    docker("restart", "--timeout", "30", CONTAINER, timeout=50)
    for _ in range(30):
        time.sleep(1)
        try:
            new = live()
            if new != started:
                break
        except ValueError:
            pass
    else:
        raise RuntimeError("unhealthy after restart")
    state.update(started=new, advertised=address(new))
    persist(state)
    if state["advertised"] != resolve():
        raise RuntimeError("STUN mismatch")
    state.update(pending=None, verified=new)
    persist(state)
    print("refreshed and aligned", HOST)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--apply", action="store_true", help="Allow refresh when stable and idle"
    )
    args = parser.parse_args()
    try:
        main(args.apply)
    except Exception as exc:
        print("DDNS check failed:", type(exc).__name__, file=sys.stderr)
        sys.exit(1)
