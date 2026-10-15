# Backend remediation — concurrency (OC-04/05/06/09/10/11)

Base: `integration` at `8519943ccc4be10b15fbba2317c19f1937feb5ea`.
The advance from initial base `fa1e5d8` changed agent instructions and build documentation only; code verification remains applicable.
Original findings: [audit PR #195](https://github.com/socir9/OrbitChat/pull/195).

## Changes

- **OC-04:** create/update/delete role mutations acquire the parent server lock before role-row locks and authorization/grant checks. Update/delete refresh the locked role. The existing reorder implementation shares this parent lock, preventing opposite role acquisition across requests. PostgreSQL concurrent reorder regression asserts completion within a bounded timeout and unique contiguous positions.
- **OC-05:** first read markers use PostgreSQL `INSERT ... ON CONFLICT DO NOTHING` against the existing user/scope uniqueness constraint, then serialize existing-row updates with `FOR UPDATE` and refreshed state. A later older message cannot move the marker backwards. Concurrent first writes and a subsequent stale write produce one marker at the newest message.
- **OC-06:** validation errors exclude raw input and non-serializable Pydantic context; echo only a bounded string request ID. A malformed ACK returns JSON and the same receiver processes its next valid heartbeat.
- **OC-09:** each WebSocket owns a UUID and a separate presence key, including multiple sockets sharing the same device session. Disconnect removes only its own key. Existing status priority and TTL are preserved; real Redis regression keeps the other socket online/idle until its own disconnect.
- **OC-10:** cancel and await the previous typing task before replacing it. A timeout removes target/timer state only if it owns that timer. The cancelled predecessor regression retains the replacement. The existing timeout test now registers the task as its owner, matching production behavior.
- **OC-11:** saturate retry attempts at PostgreSQL SMALLINT maximum 32767; pending rows at that value still publish and commit successfully through real Redis. Stream ordering/locks and durable rows remain unchanged.

## Compatibility and rollout

No schema migration, dependency, public HTTP/WebSocket response shape or client change. Existing presence key format remains available for non-WebSocket callers; gateway-owned keys have a connection suffix. Roll out through review, observe role mutation deadlocks, unread markers across two devices, socket disconnect/reconnect presence, and outbox recovery after a disposable Redis outage. No production changes or client-media tests performed. Global Redis SCAN cost is OC-13 and is not claimed fixed by the connection-identity correction.

## Test Evidence

The external Compose override mounts this worktree read-only at `/audit` with locked dependencies, `PYTHONPATH=/audit/src`, telemetry/bytecode disabled and independent disposable service data. It reuses the local-only MinIO health proxy correction described in the realtime report.

Earlier attempts: duplicate unit/integration test basenames caused collection failure (renamed unit file); a restart between sessions left disposable services stopped, so that run was aborted and services restarted; then one existing timeout fixture lacked task ownership (updated to match production). The final 63-test run below exited zero. No failed attempt is counted as PASS.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.concurrency.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/unit/test_concurrency_remediation_unit.py tests/integration/test_concurrency_remediation.py tests/unit/test_realtime_unit.py tests/unit/test_presence_typing_faults.py tests/integration/test_unread_state.py tests/integration/test_communities_api.py tests/unit/test_auth_security.py tests/unit/test_realtime_publisher_faults.py",
      "environment": "Docker Python 3.12.13; disposable PostgreSQL/Redis/MinIO/LiveKit project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "63 passed in 14.58s; local concurrency-release.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.concurrency.yaml run --rm --no-deps backend-test pyright src/orbitchat/communities/role_service.py src/orbitchat/messages/service.py src/orbitchat/presence/service.py src/orbitchat/realtime/gateway.py src/orbitchat/realtime/publisher.py",
      "environment": "Docker Python 3.12.13; disposable PostgreSQL/Redis/MinIO/LiveKit project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-concurrency/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/communities/role_service.py src/orbitchat/messages/service.py src/orbitchat/presence/service.py src/orbitchat/realtime/gateway.py src/orbitchat/realtime/publisher.py tests/unit/test_concurrency_remediation_unit.py tests/integration/test_concurrency_remediation.py tests/unit/test_realtime_unit.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 8 files already formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-concurrency/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/communities/role_service.py src/orbitchat/messages/service.py src/orbitchat/presence/service.py src/orbitchat/realtime/gateway.py src/orbitchat/realtime/publisher.py tests/unit/test_concurrency_remediation_unit.py tests/integration/test_concurrency_remediation.py tests/unit/test_realtime_unit.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; 8 files already formatted"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN \u2014 native Windows backend/client tests",
      "environment": "No Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Backend-only changes, verified in Linux Docker; no client release requested."
    }
  ],
  "limitations": [
    "Focused backend tests only; no full suite/E2E or Windows/Android runtime.",
    "GitHub Actions deliberately skipped, not passing; local evidence is self-reported.",
    "Role lock serializes mutations per server; load characteristics still need production observation."
  ]
}
```
