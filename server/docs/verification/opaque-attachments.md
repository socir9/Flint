# Opaque attachment acceptance

Date: 2026-10-08. Source candidate: `fix/native-call-message-actions`.

Attachments may claim `application/octet-stream` with any sanitized filename. Their
bytes remain opaque: no MIME promotion, image dimensions, decoder or voice metadata.
The existing size/SHA-256, authorization, quarantine, scanner policy and immutable
verified-object promotion still apply. Avatar and voice purposes cannot use this
fallback; known media claims retain extension and byte validation. The OpenAPI
change is descriptive only. Clients use this MIME for unsupported file types.

The 15 new unit cases cover sanitized names, raw bytes and `FileBytes`, zero body
reads during opaque inspection, strict avatar/voice purposes and unchanged typed
media rejection. Seven new HTTP cases use real PostgreSQL, Redis and MinIO for
archive/executable/HTML/extensionless roundtrips, exact bytes/hash, recipient and
outsider access, `Content-Disposition: attachment`, `nosniff`, and checksum/scanner
failure states. Scanner outage and infection verdicts use controlled test adapters;
they do not establish real ClamAV detection or production scanning acceptance.

## Environment and retained failures

Linux Python 3.12.13 in `orbitchat-backend-native019:test`, launched by Docker from
Windows. Current `server` and `contracts` are bound read-only at `/workspace/server`
and `/workspace/contracts`; working directory is `/workspace/server`. Integration
uses only task-owned `orbitchat-rust-0f4fad697c_dev` (10.253.77.0/24). Its generated
service settings are inherited in process without copying credentials into source
or logs; `ORBITCHAT_RUN_INTEGRATION=1` and `DISABLE_TELEMETRY=1` are set. Artifacts map
to the task worktree's `.tmp/message-actions-ui` directory.

The first full run returned 317 PASS / 1 FAIL: the existing
`test_cross_instance_outbox_publisher_is_ordered_and_idempotent` expected three
unpublished events and observed zero. Inspection confirmed the separately running
fixture API had `realtime_publisher_enabled=True`. Only that owned API container
was paused during the rerun; the test clients themselves own their API instances.
The unchanged test passed, as did all 318 tests. The fixture API was unpaused and
read back as `running paused=false`. Original log/JUnit are retained.

The new unit tests first returned 10 FAIL / 5 PASS against the old allowlist and
byte detector. Initial formatting reported one new unit file; the final full
format check reports 153 formatted files. No skip, exclusion, threshold reduction
or production behavior change was used to resolve a failing existing test.

## Test Evidence

Commands below are the exact executable commands inside the stated container.
`/artifacts` is the local artifact bind, not a CI upload. Results are self-reported
from process exit status and retained JUnit/logs.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider tests/unit/test_opaque_attachments.py","environment":"Pre-fix source; orbitchat-backend-native019:test; network none","result":"FAIL","source":"self-reported","artifact":"Retained tool output f74e16","reason":"Expected red baseline: 10 failed, 5 passed; octet-stream attachments rejected or sniffed"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider tests/unit/test_opaque_attachments.py tests/unit/test_upload_validation.py tests/unit/test_upload_streaming.py tests/unit/test_upload_service_faults.py","environment":"Current source; orbitchat-backend-native019:test; network none","result":"PASS","source":"self-reported","artifact":".tmp/message-actions-ui/backend-targeted.log","reason":"Exit 0; 48 passed"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider --junitxml=/artifacts/backend-full-junit.xml","environment":"Owned integration network; fixture API initially also publishing outbox events","result":"FAIL","source":"self-reported","artifact":".tmp/message-actions-ui/backend-full.log; backend-full-junit.xml","reason":"Exit 1; 317 passed, 1 existing outbox test failed due to competing fixture API publisher"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/backend-coverage.json --cov-fail-under=90 --junitxml=/artifacts/backend-full-v2-junit.xml","environment":"Owned integration network; only fixture API paused; COVERAGE_FILE=/artifacts/backend.coverage","result":"PASS","source":"self-reported","artifact":".tmp/message-actions-ui/backend-full-v2.log; backend-full-v2-junit.xml; backend-coverage.json","reason":"Exit 0; 318 passed, 0 failed/errors/skipped; 97.97409924349276% combined coverage against unchanged 90% gate"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff format --check --no-cache .","environment":"Current source; orbitchat-backend-native019:test; network none","result":"PASS","source":"self-reported","artifact":".tmp/message-actions-ui/backend-format.log","reason":"Exit 0; 153 files already formatted"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff check --no-cache .","environment":"Current source; orbitchat-backend-native019:test; network none","result":"PASS","source":"self-reported","artifact":".tmp/message-actions-ui/backend-ruff.log","reason":"Exit 0; all checks passed"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pyright","environment":"Current source; orbitchat-backend-native019:test; network none","result":"PASS","source":"self-reported","artifact":".tmp/message-actions-ui/backend-pyright.log","reason":"Exit 0; 0 errors, 0 warnings, 0 informations"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python scripts/export_openapi.py --output /workspace/contracts/openapi.yaml","environment":"Current source; orbitchat-backend-native019:test; network none; writable contracts bind for generation only","result":"PASS","source":"self-reported","artifact":"contracts/openapi.yaml; contract tests in backend-full-v2-junit.xml","reason":"Exit 0; generated difference is only the content_type description; full contract tests passed"},
    {"platform":"Windows","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider","environment":"Native Windows Python backend","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Backend development and acceptance used Linux containers per project policy"}
  ],
  "limitations": [
    "Hosted CI was not used for validation.",
    "Opaque MIME acceptance was tested locally; this report does not claim deployment of the changed API.",
    "Real ClamAV recognition and production scanner capacity are separate from the controlled verdict/outage tests.",
    "Native Windows Python backend was not run; the Windows native client is validated in the combined task report."
  ]
}
```

## Related live RTC operation

The parent task separately reports backup and readback of the deployed LiveKit
configuration, restricted ICE interfaces to its verified egress subnet, and public
single/dual connection probes. Those operations are outside this source subtask and
must use the parent task's evidence; no deployment template was edited here.
