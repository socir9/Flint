# Unscanned unrestricted attachments — local backend evidence

Date: 2026-10-09. Candidate: `feat/native-chat-polish-012`, isolated checkout based
on integration `46d5b69616b6aa7ad9652df86d046c9fac796632`. Validation used the current
uncommitted source; `artifacts/upload-policy-012/final-source.json` binds the exact
source, tests, migration, lock and OpenAPI bytes. No commit, production connection,
production deployment or hosted CI was performed by this backend subtask.

`malware_scanner_mode=disabled` is now the default and valid in production. This
policy bypasses scanner calls at completion and omits the scanner from readiness.
New completions report `not_scanned`. Optional explicit ClamAV policy retains its
existing behavior; historical clean verdicts remain historical provenance. Pending
or quarantined scanner-blocked uploads can retry within their retention window;
historical rejected/expired objects are not revived.

Ordinary attachments ignore application byte and aggregate quota ceilings. Unknown
MIME/extension claims and invalid media bytes become opaque download-only files.
Empty attachments are valid. Avatar/voice nonempty, MIME, image/decode and duration
guards remain. Authorization, exact signed POST size, SHA-256 verification,
download disposition/nosniff, disk streaming, cancellation and immutable object
promotion remain enforced. Migration `20261009_0013` changes three CHECK constraints
from positive to nonnegative sizes without rewriting rows. A downgrade after empty
files exist fails atomically; it never deletes or changes user data.

## Results and environment

Final complete suite: **338 passed, 0 failed, 0 errors, 0 skipped**, exit 0, combined
branch/statement coverage **97.80%**, unchanged 90% gate. Format (161 files), Ruff,
strict Pyright and Alembic model parity all exited 0. The focused suite passed
18 tests; the final full suite also includes two deployment-helper tests.

Tests run in Linux Python 3.12.13 using `orbitchat-backend-native019:test` launched
from Windows PowerShell. Mounted current source is selected explicitly with
`PYTHONPATH=/workspace/server/src`; `server` and `contracts` are read-only. The
task-owned Compose project `orbitchat-upload012` provides PostgreSQL, Redis, MinIO
and LiveKit on isolated `10.253.79.0/24`; no scanner or externally exposed host port
is required. Existing projects, volumes, containers and historical artifacts were
not deleted or restarted. The integration fixture explicitly selects the legacy
development scanner for existing optional-scanner fault tests; new policy tests
select disabled and install a scanner adapter that fails if either method is called.

The built image `orbitchat-backend:012-candidate` has local Docker image ID
`sha256:d128fbe253fe9d45348edeec950ad0d37a3d138ce22b34219ff3b4e733a5c4bd`.
All 87 baked Python source files matched current source. The actual runtime ran as
UID/GID `10001:10001`, read-only root, 512 MiB memory limit, and a dedicated disk-spool
volume. Readback confirmed disabled policy and revision `20261009_0013`.

Actual HTTP upload, finalization, message attachment and recipient streaming download
passed for 0 bytes and 105,906,193 bytes, with no scanner service and legacy
per-file/user/server caps deliberately set to 1 byte. Both reported `not_scanned`;
recipient SHA-256 matched and outsider access was refused. Readiness included only
database, LiveKit, Redis and storage. Synthetic payloads/accounts stayed within the
owned test stack. Two independent 101 MiB completion regressions also asserted a
real disk file, reads of at most 64 KiB, less than 8 MiB traced allocation, exact
promotion hash and scanner-blocked retry. Existing cancellation regressions passed
in the full suite. Provider multipart buffers have their own bounded allocation;
these tests do not claim constant total memory for every provider-scale file.

## Retained failures and corrections

- Expected pre-change regression: 8 failures for disabled default/readiness,
  unknown MIME fallback, and large completion/retry. After the implementation,
  the same 8 tests passed. Empty-file preparation separately failed before its
  schema/migration change.
- First non-integration sweep: 16 failures, 178 passes. Six were missing contract
  mounts; ten were former expectations for default scanning/type rejection.
  Optional scanner tests now explicitly select their policy, and changed
  attachment behavior has new assertions. No test was skipped or removed.
- Initial Compose setup could not allocate a default subnet. Inspection found an
  unused explicit subnet; no existing network was deleted. The first `--wait`
  invocation then treated the successful one-shot storage initializer as exited;
  the helper now waits for long-running services and runs initialization separately.
- Candidate full suite: 335 passes/1 OpenAPI parity failure, exit 1. The generator
  had imported the cached image's installed backend instead of the mounted source.
  Explicit `PYTHONPATH` fixed generation; all 338 final tests passed. An initial
  Ruff check flagged one list-concatenation style issue; final Ruff passes.

## Test Evidence

Exact host orchestration: `C:\Python312\python.exe server/scripts/check_upload_policy.py
full static --label final`. The helper records actual child-process argv, timestamps,
exit codes and logs in `artifacts/upload-policy-012/*.json`; these are local-process
receipts, not CI proof. Commands below are the exact commands inside the stated
Linux container. Relative artifact paths below are relative to this report.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider tests/unit/test_upload_no_scanner.py","environment":"Pre-change current-source mount; Linux Docker from Windows","result":"FAIL","source":"self-reported","artifact":"artifacts/upload-policy-012/red.log","reason":"Expected red baseline: 8 failures; unchanged focused command subsequently passed 8/8 in green.log"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider tests/unit/test_upload_no_scanner.py -k empty","environment":"Before empty-file schema/migration change; Linux Docker","result":"FAIL","source":"self-reported","artifact":"artifacts/upload-policy-012/empty-red.log","reason":"Expected size=0 validation refusal before implementation"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider -m 'not integration'","environment":"Initial current-source sweep; contracts mount absent","result":"FAIL","source":"self-reported","artifact":"artifacts/upload-policy-012/unit-initial.log","reason":"16 failed, 178 passed; six missing contract mounts and ten former scanner/type expectations; all covered in final full rerun"},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"C:\\Python312\\python.exe server/scripts/check_upload_policy.py setup migration --label setup","environment":"Docker setup; one-shot initializer included in Compose --wait","result":"FAIL","source":"self-reported","artifact":"artifacts/upload-policy-012/setup-setup.json; setup-setup.log","reason":"Compose returned 1 after initializer exited 0; separated initializer from long-running dependency health wait and reran successfully"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff check --no-cache .","environment":"Initial verification-helper lint; Linux Docker network none","result":"FAIL","source":"self-reported","artifact":"Retained tool output 4c5066","reason":"One RUF005 list concatenation style issue in check_upload_policy.py; fixed and final lint exited 0"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider --junitxml=/artifacts/candidate-b-full-junit.xml --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/candidate-b-coverage.json --cov-fail-under=90","environment":"Owned integration project; incorrect cached-source OpenAPI export","result":"FAIL","source":"self-reported","artifact":"artifacts/upload-policy-012/candidate-b-full.json; candidate-b-full.log","reason":"335 passed, 1 contract parity failure; fixed by regenerating from explicit mounted source"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider --junitxml=/artifacts/final-full-junit.xml --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/final-coverage.json --cov-fail-under=90","environment":"Current source; owned Docker integration project; Python 3.12.13","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/final-full.json; final-full.log; final-full-junit.xml; final-coverage.json; final-source.json","reason":"Exit 0; 338 passed, 0 failed/errors/skipped; 97.80% combined coverage"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff format --check --no-cache .","environment":"Current mounted server source; Docker network none","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/final-format.json","reason":"Exit 0; 161 files already formatted"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff check --no-cache .","environment":"Current mounted server source; Docker network none","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/final-lint.json","reason":"Exit 0"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pyright","environment":"Current mounted server source; Docker network none","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/final-types.json","reason":"Exit 0; 0 errors, warnings or informations"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"alembic check","environment":"Current source; owned PostgreSQL at 20261009_0013","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/final-migration-check.json","reason":"Exit 0; no new upgrade operations; actual upgrade/downgrade data preservation tested in the full suite"},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"docker build --label org.opencontainers.image.version=0.1.12 -f server/Dockerfile -t orbitchat-backend:012-candidate server","environment":"Windows Docker CLI building Linux amd64 runtime","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/runtime-build.log","reason":"Exit 0; runtime source readback matched all 87 Python files"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"python scripts/probe_upload_policy.py","environment":"Actual new image; UID10001; read-only root; 512 MiB; isolated Docker network; disabled scanner; legacy caps 1 byte","result":"PASS","source":"self-reported","artifact":"artifacts/upload-policy-012/runtime-probe.json; runtime-probe.log; runtime-readback.json; runtime-inspect.json","reason":"Exit 0; 0-byte and 105906193-byte HTTP roundtrips, recipient hashes, no-scanner readiness and outsider refusal"},
    {"platform":"Windows","kind":"automated","area":"backend","command":"python -m pytest -q -W error -p no:cacheprovider","environment":"Native Windows Python backend","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Backend execution uses Linux containers per project policy"}
  ],
  "limitations": [
    "No hosted CI used or claimed; no production connection/deployment in this subtask.",
    "Source-byte validation was on an uncommitted candidate; parent release owns commit and exact-commit delivery validation.",
    "No host GUI, physical camera, microphone, screen, notifications or speakers accessed.",
    "Technical storage/protocol, disk, transport and signed-64-bit metadata constraints remain; no claim of infinite physical capacity.",
    "Rollback after zero-byte user data exists requires forward repair or a separately selected recovery plan; automatic destructive downgrade is prohibited."
  ]
}
```

Deployment recipe: [upload-policy-012-deployment.md](upload-policy-012-deployment.md).
The configuration helper only prepares a candidate, with behavioral coverage for
retaining unrelated settings and refusing checkpoint overwrite. Root owns review
and any actual production activation or scanner stop.
