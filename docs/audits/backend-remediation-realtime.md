# Backend remediation — realtime (OC-01, OC-03, OC-08)

Base: `integration` at `8519943ccc4be10b15fbba2317c19f1937feb5ea`.
The initial base `fa1e5d8` was advanced before committing; the intervening changes affect agent instructions and build documentation only, so existing code-test results remain applicable.
Original findings and evidence: [audit PR #195](https://github.com/socir9/OrbitChat/pull/195).
This is implementation of those findings, not a new repository audit.

## Changes

- **OC-01:** refresh channel permissions and fanout recipients after the channel lock. Independently authorize message, reaction, typing, channel, voice-membership and read-marker payloads against current membership/roles/overrides and bidirectional direct-message blocks for replay and immediately before WebSocket delivery. Acquire the transport lock before this authorization so a queued send cannot carry a permission snapshot from before waiting for another send. Close the read-only database session before transport I/O; do not hold SQL mutation locks while sending.
- Denied durable events retain their event ID, sequence and timestamp, with the already-supported `connection.heartbeat` type and empty data. This preserves ACK/replay continuity without exposing message content, resource identifiers or a new unsupported event type. Events already handed to the transport cannot be recalled; delivery authorization does not claim that guarantee.
- **OC-03:** obtain the stream high-water and rows from one PostgreSQL statement/MVCC snapshot; validate every sequence including the tail. Missing interior or tail rows require `resync_required`, including very large high-water values without allocating a sequence-sized array. Retention uses `published_at`, protects earlier unpublished/recent events, and deletes only a locked contiguous prefix per recipient, including with `SKIP LOCKED` and a one-row batch.
- **OC-08:** compare viewers before/after channel visibility and override changes. Former viewers receive `channel.deleted` containing only server/channel IDs; current viewers receive the existing update. All recipients share one globally sorted sequence allocation, avoiding opposite lock order between the two groups. Delivery strips any additional invalidation metadata.

## Compatibility and rollout

No schema migration, dependencies, endpoint/response field additions or client release required. Desktop and Android share a strict event decoder that already accepts durable heartbeats and `channel.deleted`; the former is ignored after advancing its cursor. Channel clients should remove the local channel on the existing invalidation. Current native UI has no channel-list state to modify. Roles, membership removal, kick and ban are enforced by delivery-time permission evaluation; channel override/privacy changes also emit the invalidation described above.

Deploy through the normal review process only. Observe denied/reconnect behavior on a disposable private channel with two accounts, revoke access while a socket is connected, then reconnect with the previous cursor. Confirm no content reaches the revoked user, owner delivery still works and retention produces either a complete replay or explicit resynchronization. Monitor authorization-query latency and reconnect rates before broad rollout. No production changes were made.

## Test Evidence

Linux, Docker, Python 3.12.13, locked backend dependencies; disposable PostgreSQL/Redis/MinIO/LiveKit Compose project `orbitchat-remediation`, separate database/volume from application data. The external override selects the cached backend-test image, read-only source at `/audit`, `PYTHONPATH=/audit/src`, disables bytecode/telemetry, and fixes the local MinIO health command to ignore the injected HTTP proxy. It changes no repository application configuration.

The original 40-test scoped run passed (34.27 s). After the final type-only retention comprehension, its five relevant integration tests passed (3.50 s). Final release run and precise command/result are recorded below.

Earlier setup failures: MinIO health used the injected proxy; the local-only override corrected it. Ruff initially attempted a read-only cache; final checks use `--no-cache`. Pyright initially rejected conversion of SQLAlchemy rows to a dictionary; the explicit typed comprehension passed. These earlier failures are not reported as successful checks.

A fresh read-only security review identified authorization before the send lock and non-prefix retention with `SKIP LOCKED`; both were corrected with focused regressions. Review did not run a second audit.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.override.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_realtime_remediation.py tests/integration/test_realtime.py tests/integration/test_maintenance.py tests/integration/test_permission_matrix.py tests/unit/test_realtime_authorization_lock.py tests/unit/test_maintenance_cleanup.py tests/unit/test_permissions.py",
      "environment": "Docker cached backend-test, disposable Compose services",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "25 passed in 15.58s; local realtime-release.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.override.yaml run --rm --no-deps backend-test pyright src/orbitchat/communities/channel_service.py src/orbitchat/maintenance/service.py src/orbitchat/messages/service.py src/orbitchat/permissions/service.py src/orbitchat/realtime/gateway.py src/orbitchat/realtime/outbox.py src/orbitchat/realtime/authorization.py",
      "environment": "Docker cached backend-test, disposable Compose services",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-remediation/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/communities/channel_service.py src/orbitchat/maintenance/service.py src/orbitchat/messages/service.py src/orbitchat/permissions/service.py src/orbitchat/realtime/gateway.py src/orbitchat/realtime/outbox.py src/orbitchat/realtime/authorization.py tests/integration/test_realtime_remediation.py tests/unit/test_realtime_authorization_lock.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 9 files already formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-remediation/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/communities/channel_service.py src/orbitchat/maintenance/service.py src/orbitchat/messages/service.py src/orbitchat/permissions/service.py src/orbitchat/realtime/gateway.py src/orbitchat/realtime/outbox.py src/orbitchat/realtime/authorization.py tests/integration/test_realtime_remediation.py tests/unit/test_realtime_authorization_lock.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 9 files already formatted"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN \u2014 native Windows backend/client suite",
      "environment": "No Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Backend-only change validated in Linux Docker; no GUI, media-device or client release tests requested."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.override.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_realtime_remediation.py tests/unit/test_realtime_authorization_lock.py tests/integration/test_realtime.py tests/unit/test_realtime_unit.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #198",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "25 passed in 16.26s; review-198-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.override.yaml run --rm --no-deps backend-test pyright src/orbitchat/realtime/gateway.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #198",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-remediation/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/realtime/gateway.py tests/integration/test_realtime_remediation.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #198",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed / 2 files already formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-remediation/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/realtime/gateway.py tests/integration/test_realtime_remediation.py",
      "environment": "Docker; disposable orbitchat-remediation services; Codex Review follow-up #198",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed / 2 files already formatted"
    }
  ],
  "limitations": [
    "No full suite, E2E, Windows/Android runtime, production or load tests.",
    "GitHub Actions intentionally skipped; local results are self-reported and do not satisfy CI evidence gates.",
    "Delivery permission checks add database reads; production latency needs observation."
  ]
}
```


## Codex Review follow-up — PR #198

Review comment [4281639043](https://github.com/socir9/OrbitChat/pull/198#discussion_r4281639043)
correctly identified duplicate projection during fetch and send. `load_replay`
now returns immutable internal envelopes after the same single-snapshot continuity
check; only `_send_event` projects after acquiring the send lock. Both initial
replay and gap recovery use that path. The database connection is returned after
fetch, without per-event authorization queries. Current access is still checked
at delivery, including a revocation while waiting on the transport lock. Wire
format and denied-event sequence preservation remain unchanged.

A PostgreSQL regression with 500 retained protected envelopes originally failed:
projection was awaited 500 times while fetching. It now asserts one SQL statement,
zero projections while loading, exactly one when sending a selected envelope,
and an empty denied heartbeat with the same sequence. The existing revoke/private
channel test now asserts redaction at actual delivery (mock transport and real
WebSocket), rather than expecting an internal fetch result to be pre-authorized.
The initial new-test fixture attempted to insert an already-created EventSequence;
it was corrected to advance the existing stream before reproducing the real issue.
Final focused checks: 25 PASS, scoped Ruff/format PASS, Pyright zero errors. No full
suite, client runtime, production changes, merge, or manual Actions dispatch.
