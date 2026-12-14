from __future__ import annotations

import hashlib
import subprocess
from pathlib import Path
from uuid import uuid4

import pytest
from fastapi.testclient import TestClient

from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community, _prepare, _upload
from tests.unit.test_playback import atom, movie
from tests.unit.test_playback_formats import generated

pytestmark = pytest.mark.integration


def test_playback_auth_ranges_virtual_faststart_and_unchanged_original(
    api_client: TestClient,
) -> None:
    owner, _ = _account(api_client, "play.owner")
    member, _ = _account(api_client, "play.member")
    outsider, _ = _account(api_client, "play.outside")
    _, channel = _community(api_client, owner, member)
    header = atom(b"ftyp", b"isom\0\0\0\0")
    data = header + atom(b"mdat", b"video bytes" * 200) + movie(len(header) + 8)
    prepared = _prepare(
        api_client, owner, channel, data, filename="film.mov", content_type="video/quicktime"
    ).json()
    _upload(prepared, data, "film.mov", "video/quicktime")
    identifier = prepared["id"]
    base = f"/api/v1/uploads/{identifier}"
    assert api_client.get(base + "/playback", headers=authorization(owner)).status_code == 404
    completed = api_client.post(base + "/complete", headers=authorization(owner), json={})
    assert completed.status_code == 200, completed.text
    nonce = str(uuid4())
    message = api_client.post(
        f"/api/v1/channels/{channel}/messages",
        headers={**authorization(owner), "Idempotency-Key": nonce},
        json={
            "client_nonce": nonce,
            "content": "movie",
            "attachment_ids": [identifier],
        },
    )
    assert message.status_code == 201, message.text
    for suffix in ["/playback", "/playback/content", "/playback/transcode"]:
        assert api_client.get(base + suffix).status_code == 401
        assert api_client.get(base + suffix, headers=authorization(outsider)).status_code == 404
    metadata = api_client.get(base + "/playback", headers=authorization(member)).json()
    assert metadata["mode"] == "faststart"
    headers = {**authorization(member), "Range": "bytes=0-127", "If-Range": metadata["etag"]}
    result = api_client.get(base + "/playback/content", headers=headers)
    assert result.status_code == 206, result.text
    assert result.headers["content-range"] == f"bytes 0-127/{len(data)}"
    assert result.headers["etag"] == metadata["etag"]
    assert result.headers["x-block-sha256"] == hashlib.sha256(result.content).hexdigest()
    assert result.content[len(header) + 4 : len(header) + 8] == b"moov"
    assert api_client.get(base + "/content", headers=authorization(member)).content == data
    headers["If-Range"] = '"wrong"'
    assert api_client.get(base + "/playback/content", headers=headers).status_code == 412
    headers.pop("If-Range")
    headers["Range"] = f"bytes={len(data)}-"
    unavailable_range = api_client.get(base + "/playback/content", headers=headers)
    assert unavailable_range.status_code == 416
    assert unavailable_range.headers["content-range"] == f"bytes */{len(data)}"
    for range_header in ({}, {"Range": "bytes=0-2,4-7"}):
        rejected = api_client.get(
            base + "/playback/content", headers={**authorization(member), **range_header}
        )
        assert rejected.status_code == 422


def test_android_compatible_api_streams_real_private_minio_object(
    api_client: TestClient,
    tmp_path: Path,
) -> None:
    token, _ = _account(api_client, "compatible.owner")
    peer, _ = _account(api_client, "compatible.peer")
    _, channel = _community(api_client, token, peer)
    data = generated(tmp_path, "avi", "mpeg4")
    prepared = _prepare(
        api_client, token, channel, data, filename="owned.avi", content_type="video/x-msvideo"
    ).json()
    _upload(prepared, data, "owned.avi", "video/x-msvideo")
    base = f"/api/v1/uploads/{prepared['id']}"
    ready = api_client.post(base + "/complete", headers=authorization(token), json={})
    assert ready.status_code == 200, ready.text
    metadata = api_client.get(base + "/playback?compatible=true", headers=authorization(token))
    assert metadata.status_code == 200, metadata.text
    assert metadata.json()["mode"] == "transcode"
    assert metadata.json()["duration_ms"] > 0
    result = api_client.get(
        base + "/playback/transcode?start=0.2&quality=480", headers=authorization(token)
    )
    assert result.status_code == 200, result.text
    assert result.headers["content-type"].startswith("video/mp4")
    assert result.content[4:8] == b"ftyp"
    decoded = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", "pipe:0", "-f", "null", "-"],
        input=result.content,
        capture_output=True,
        timeout=10,
    )
    assert decoded.returncode == 0, decoded.stderr.decode()
    assert api_client.get(base + "/content", headers=authorization(token)).content == data
