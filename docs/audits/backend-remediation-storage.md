# Backend remediation — storage lifecycle and SQL (OC-07, OC-12)

Base: integration `8519943ccc4be10b15fbba2317c19f1937feb5ea`. Independent of #198/#199/#200.
Original findings: [audit PR #195](https://github.com/socir9/OrbitChat/pull/195).

## Changes

**OC-07:** channel/server hard deletion retires READY attachment/voice objects before message/attachment cascades, in the same transaction. Server deletion locks channels, then message rows in UUID order, then storage (matching single-message deletion), fencing concurrent message insertion while collecting references. SQL subqueries avoid materializing every attachment ID or a giant parameter list. Profile avatar/banner, server icon and other message references exclude an object from retirement. Individual message deletion already had the retirement path and remains unchanged.

The existing legacy cleanup and multipart cleanup perform physical removal, preserve failures for retry and record completion only after successful deletion. Regressions cover both channel/server cascades, legacy and multipart rows, shared profile references, other-server attachments, old unattached candidates, failed deletion/retry, and cleanup completion. Existing cleanup/orphan sweep is preserved; no historical cleanup was executed.

New separate read-only inventory: `python -m orbitchat.uploads.ready_orphans --before <timezone-aware ISO timestamp> --limit 100`. The explicit cutoff and bounded report page identify old unattached READY attachment/voice candidates; it excludes every known profile/server/message reference and enforces PostgreSQL READ ONLY. It has no deletion switch. Unattached READY may be awaiting a delayed message submission: a candidate is not proof of safe deletion. Historical cleanup requires a separately reviewed policy and operation. The existing object-key orphan sweeper has different semantics and is not replaced.

**OC-12:** member list fetches members/users/profiles in one joined query and roles in one bulk query; single-member response construction is reused. Ordering, role IDs, active state, timeout projection and HTTP envelope remain unchanged. On the same tiny isolated fixture, including permission checks: **N=2: 9→6 SQL statements; N=10: 25→6**. New assertions compare complete old/new response snapshots. No breaking default pagination was added; response volume still grows with member count and future optional pagination requires client coordination.

## Compatibility, rollout and limits

No schema migration, dependencies, API/event fields, attachment quotas/size limits or scanner changes. No historical objects or production data were removed. For acceptance, delete a disposable channel with both upload protocols, observe DELETED metadata then physical cleanup; simulate storage downtime and verify pending rows recover. Confirm profile files and attachments elsewhere remain downloadable. Watch delete-transaction duration for very large channels; lock acquisition intentionally prioritizes integrity over a large asynchronous cascade redesign. Multipart cleanup's existing I/O under SQL locks is OC-16 and is not claimed fixed here.

## Test Evidence

The cached backend image uses locked dependencies, read-only source and separate disposable service data through the external Compose override. The final four regressions passed after moving the new inventory into its own module, preserving the existing orphan sweeper. No production inventory or broad destructive audit script ran.

Initial authoring/lint issues were corrected (settings fixture bucket name, unused variable and wrapped long strings); no failed check is counted as PASS. The first three new tests passed, then the SQL measurement was expanded to ten members. Relevant existing upload/multipart/community regressions passed in the 27-test run.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.storage.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_storage_remediation.py tests/integration/test_communities_api.py tests/integration/test_uploads_api.py::test_attachment_upload_message_authorization_download_and_cleanup tests/integration/test_uploads_api.py::test_cleanup_records_expiry_but_retries_failed_physical_delete tests/integration/test_multipart_api.py",
      "environment": "Docker Python 3.12.13, isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "27 passed in 25.42s; storage-release.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.storage.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q -s --maxfail=1 tests/integration/test_storage_remediation.py",
      "environment": "Docker Python 3.12.13, isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "4 passed in 5.57s; storage-measurement.log; N=2:9\u21926 queries, N=10:25\u21926 queries"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.storage.yaml run --rm --no-deps backend-test pyright src/orbitchat/communities/common.py src/orbitchat/communities/server_service.py src/orbitchat/communities/channel_service.py src/orbitchat/uploads/lifecycle.py src/orbitchat/uploads/ready_orphans.py",
      "environment": "Docker Python 3.12.13, isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "0 errors, 0 warnings, 0 informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.storage.yaml run --rm --no-deps backend-test python -m orbitchat.uploads.ready_orphans --before 2026-10-01T00:00:00+00:00 --limit 10",
      "environment": "Docker Python 3.12.13, isolated Compose project orbitchat-remediation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "read-only JSON report; dry_run=true; no candidate on disposable fixture database"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-storage/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff check --no-cache src/orbitchat/communities/common.py src/orbitchat/communities/server_service.py src/orbitchat/communities/channel_service.py src/orbitchat/uploads/lifecycle.py src/orbitchat/uploads/ready_orphans.py tests/integration/test_storage_remediation.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; six files formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --user 1000 --network none -v /workspace/work/orbitchat-storage/server:/audit -w /audit orbitchat-integration-backend-test:latest ruff format --check --no-cache src/orbitchat/communities/common.py src/orbitchat/communities/server_service.py src/orbitchat/communities/channel_service.py src/orbitchat/uploads/lifecycle.py src/orbitchat/uploads/ready_orphans.py tests/integration/test_storage_remediation.py",
      "environment": "Docker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "All checks passed; six files formatted"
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
      "reason": "Backend-only changes checked with focused Linux Docker tests."
    }
  ],
  "limitations": [
    "Focused backend tests, no full suite/E2E or Windows/Android runtime.",
    "No production migration/deletion/benchmark; small SQL counts are not a throughput claim.",
    "Historical READY candidates require manual review; no automatic sweep was added.",
    "Hosted CI deliberately skipped; local results are self-reported."
  ]
}
```

Final lock-order review: the independent spec reviewer identified a pre-existing
sequence/channel cycle in server deletion. The deletion fence and retirement now
run **before** fanout in both channel/server deletion: server → channel → message
→ storage → event sequence. A gated PostgreSQL regression holds a message row,
waits until deletion reaches that row, and verifies the writer can allocate its
event before releasing the message; both deletion paths then complete. This also
avoids a message/sequence cycle with concurrent individual message deletion.

Final command: `docker compose -p orbitchat-remediation -f compose.test.yaml -f /workspace/work/remediation-evidence/compose.storage.yaml run --rm --no-deps backend-test python -m pytest -p no:cacheprovider -q --maxfail=1 tests/integration/test_storage_remediation.py` — Linux Docker, **PASS**, exit 0, **6 passed in 6.37s**, local `storage-lock-order-final.log`. Scoped Ruff check/format passed after the test addition. The earlier 27-test result still covers the unchanged cleanup and member implementations. Independent standards review found no concrete issue.
