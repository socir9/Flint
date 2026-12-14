"""Synthetic HTTP probe for the task-owned Linux runtime; never targets production."""

from __future__ import annotations

import hashlib
import json
import tempfile
from uuid import uuid4

import httpx2


def require(response: httpx2.Response, status: int) -> dict:
    if response.status_code != status:
        raise RuntimeError(f"HTTP probe expected {status}, received {response.status_code}")
    return response.json()


def main() -> None:
    base = "http://orbitchat-upload012-api:8000"
    with httpx2.Client(base_url=base, trust_env=False, timeout=180) as client:
        health = require(client.get("/api/v1/health/ready", headers={"Host": "api"}), 200)
        assert health["status"] == "ready" and "scanner" not in health["components"]
        accounts = []
        for role in ("owner", "member", "outsider"):
            user = require(
                client.post(
                    "/api/v1/auth/register",
                    headers={"Host": "api"},
                    json={
                        "username": f"probe.{role}.{uuid4().hex[:12]}",
                        "display_name": f"Probe {role}",
                        "password": "synthetic local probe password",
                        "device_name": "headless test",
                    },
                ),
                201,
            )
            accounts.append({"Authorization": f"Bearer {user['access_token']}", "Host": "api"})
        owner, member, outsider = accounts
        server = require(client.post("/api/v1/servers", headers=owner, json={"name": "Probe"}), 201)
        channel = require(
            client.post(
                f"/api/v1/servers/{server['id']}/channels",
                headers=owner,
                json={"type": "text", "name": "files"},
            ),
            201,
        )
        invite = require(
            client.post(f"/api/v1/servers/{server['id']}/invites", headers=owner, json={}), 201
        )
        require(client.post(f"/api/v1/invites/{invite['code']}/join", headers=member, json={}), 200)
        results = []
        for size in (0, 101 * 1024 * 1024 + 17):
            digest = hashlib.sha256()
            with tempfile.TemporaryFile("w+b") as source:
                remaining = size
                while remaining:
                    chunk = b"\x00\xff" * min(32 * 1024, remaining // 2)
                    if not chunk:
                        chunk = b"\x00"
                    source.write(chunk)
                    digest.update(chunk)
                    remaining -= len(chunk)
                prepared = require(
                    client.post(
                        "/api/v1/uploads/prepare",
                        headers=owner,
                        json={
                            "filename": "opaque.custom",
                            "content_type": "application/x-custom",
                            "size": size,
                            "checksum_sha256": digest.hexdigest(),
                            "purpose": "attachment",
                            "channel_id": channel["id"],
                        },
                    ),
                    201,
                )
                source.seek(0)
                with httpx2.Client(trust_env=False, timeout=180) as storage:
                    response = storage.post(
                        prepared["upload_url"],
                        data=prepared["upload_fields"],
                        files={"file": ("opaque.custom", source, "application/octet-stream")},
                    )
                    assert response.status_code in {200, 204}
                completed = require(
                    client.post(
                        f"/api/v1/uploads/{prepared['id']}/complete", headers=owner, json={}
                    ),
                    200,
                )
                assert completed["scan_status"] == "not_scanned"
                assert completed["checksum_sha256"] == digest.hexdigest()
                require(
                    client.post(
                        f"/api/v1/channels/{channel['id']}/messages",
                        headers={**owner, "Idempotency-Key": str(uuid4())},
                        json={"attachment_ids": [prepared["id"]]},
                    ),
                    201,
                )
                actual = hashlib.sha256()
                received = 0
                with client.stream("GET", completed["download_path"], headers=member) as download:
                    assert download.status_code == 200
                    assert download.headers["content-length"] == str(size)
                    assert download.headers["content-type"] == "application/octet-stream"
                    assert download.headers["content-disposition"].startswith("attachment;")
                    assert download.headers["x-content-type-options"] == "nosniff"
                    for chunk in download.iter_bytes(64 * 1024):
                        received += len(chunk)
                        actual.update(chunk)
                assert received == size and actual.hexdigest() == digest.hexdigest()
                assert client.get(completed["download_path"], headers=outsider).status_code == 404
                results.append(
                    {"size": size, "sha256": actual.hexdigest(), "scan_status": "not_scanned"}
                )
        print(
            json.dumps(
                {
                    "status": "passed",
                    "readiness_components": sorted(health["components"]),
                    "uploads": results,
                    "recipient_hash_verified": True,
                    "outsider_denied": True,
                }
            )
        )


if __name__ == "__main__":
    main()
