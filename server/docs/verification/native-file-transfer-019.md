# Native 0.1.9 backend transfer validation — local, 2026-10-08

The backend changes remove default application byte ceilings, stream/spool/hash transfers with
bounded buffers and separately bounded avatar decoder resources, publish the exact inspected
snapshot under an immutable private key, and expose malware-scan provenance to senders and recipients. Positive operator quotas still
apply. The explicitly approved scanner-size exception is opt-in and never labels a file clean;
avatars remain scan-required because profile UI has no recipient warning. Media diagnostics add
safe technical error codes and phases without logging SDK payloads.

Final local result: **290 passed, 0 failed, 0 skipped** in the complete backend suite; 69 focused
regressions also passed. Combined statement/branch coverage is **97.9838%**, above the unchanged
90% gate (98.55% statements, 95.37% branches). Formatting, Ruff, strict Pyright, six contract tests,
empty-database migration and Alembic drift verification passed. Hosted CI was not used.

The exact source-file digest manifest and child-process commands/exit codes are in
[the sanitized results](native-file-transfer-019-results.json). The tested working tree is identified
by manifest SHA-256 `85bd45f957ed3a9a1441e04434af7e1d7bb4e6ecd519fb957254ebcd52a36bf0`;
the report does not claim an uncommitted tree is the base Git commit.

## Actual runtime and large-file path

The actual `server/Dockerfile` image was built locally as
`sha256:91099a9437e0c6efb4162152ffc27b4ebfe4fe1dc10e27d0edfe05c21515fd9a`.
It ran as UID 10001 with a read-only root filesystem, dropped capabilities, a 16 MiB `/tmp`
tmpfs, and a separately mounted disk-backed upload spool. Ready health passed. Two synthetic
accounts prepared, uploaded through the real signed MinIO POST, completed, attached and downloaded
**105,906,193 bytes** through actual HTTP. The recipient's streamed SHA-256 equaled the sender's
digest: `4e59bc627d5427e18c9afe25832e602fb09e0b62324cafa1d41f75be64ea6af0`.
The fixture used `development_allow` and explicitly returned `scan_status=not_scanned`.

The complete probe took 3.177 seconds; individual prepare/store/complete/download observations
were 0.024/0.402/1.219/0.942 seconds. These are one local Docker fixture observation, not a WAN,
production or cross-platform benchmark. The bounded-memory regression independently processed
101 MiB plus 17 bytes and asserted peak traced Python allocation below 8 MiB. That assertion does
not measure total RSS or MinIO SDK multipart buffers.

Focused regressions exercised real MinIO replay during scanning and after READY, hash/size failures,
read failures, repeated cancellation, late storage responses, promotion file ownership, grace
retention, optional configured quotas, free SQL connections during body reads, explicit unscanned
recipient/realtime labels, avatar fail-closed behavior and safe diagnostics. ClamAV protocol and
limit cases used controlled protocol fixtures; they are not evidence of the live daemon's settings.

## Final avatar decoder review

The final review found that avatar decoding previously ran before the scanner could refuse an
unsupported file size. Avatars now receive their mandatory scanner verdict first; known size
incapacity, unverified limits, outage and malware paths cannot invoke Pillow. Attachment/voice
exception behavior is unchanged.

Each image verify/load pass borrows the spool through a reader limited to eight encoded bytes per
pixel plus 2 MiB of metadata overhead, with no read above 1 MiB and no native file handle/mmap.
Pillow dimensions must match the bounded header parser before decoding. This is image-parser
resource protection, not a reinstated attachment size policy, and does not recompress originals.
New regressions reject a sparse >2 GiB hostile PNG with peak traced Python allocation below 8 MiB,
retain an intact >5 MiB PNG and its original SHA, reject duplicate dimensions, and prove all four
scanner refusal paths precede the decoder. The full suite, focused suite, static checks and actual
runtime were rerun on the final source. Prior results, source mapping and logs remain retained.

## Failed attempts retained

- `a1-imports`: formatting/import pass found a long existing configuration string and intentional
  temporary-file ownership transfer. The string was wrapped and ownership documented.
- `a2-types`: Pyright required an explicit cancellation fallthrough after the AnyIO shield.
- `a3-focused`: 60 passed and three expiry fixtures failed the existing DB
  `expiry_after_creation` constraint after retention was extended. Fixture timestamps were corrected
  without removing expiry/cleanup assertions. `a4-focused` and `a4-full` then passed.
- `a6-imports`: Ruff requested a single combined context manager; corrected.
- `a7-types`: Pillow required an explicit BinaryIO type adapter; corrected.

Raw local logs remain private under `I:\orbi chat\.tmp\backend-native-019-20261008`; they can include
synthetic invitation URLs and SQL fixture rows and must not be uploaded. Sanitized process metadata,
coverage totals and test names are sufficient for the checked-in record. Focused and full JUnit
files are separately retained as `a8-focused-junit.xml` and `a8-full-junit.xml`; the a4
files and their earlier source binding are also preserved.

## Test Evidence

All entries below are self-reported pointers to actual local process records, not hosted-CI claims.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff check --no-cache --fix src tests (a1-imports)",
      "environment": "Earlier retained local Docker attempt; exact outer command in results JSON",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "One long configuration string and intentional transferred file ownership required corrections; final a4 lint passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pyright (a2-types)",
      "environment": "Earlier retained local Docker attempt; exact outer command in results JSON",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Cancellation shield typing required an explicit cancellation fallthrough; final a4 Pyright passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" static --tag a4",
      "environment": "Local Linux amd64 Docker, Python 3.12.13; exact inner Docker/Ruff/Pyright argv in results JSON",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "ruff format --check, ruff check and strict pyright exited 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" export --tag a3",
      "environment": "Local Docker; generated contracts/openapi.yaml, then pytest tests/contract",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Exporter exited 0; 6 contract tests passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" focused --tag a4",
      "environment": "Owned PostgreSQL, Redis, real MinIO and LiveKit containers; disk spool",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "63 passed, process exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" full --tag a4",
      "environment": "Local Docker; pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=90",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "284 passed; 97.9747% combined coverage; process exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\runtime_phase.py\"",
      "environment": "Actual server/Dockerfile image, UID10001, read-only root, 16MiB /tmp tmpfs plus disk spool; real HTTP and MinIO",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Build, startup, readiness, isolation and >101MiB sender-to-recipient verified transfer exited 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" focused --tag a3",
      "environment": "Earlier retained local attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Three test fixture expiry timestamps violated DB ordering; fixed in a4; original failure evidence retained"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN \u2014 native Windows Python backend suite",
      "environment": "Windows host orchestrated the Linux Docker suite",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "The backend deployment target and runtime proof were Linux; native client Windows coverage is recorded separately"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff check --no-cache --fix src tests (a6-imports)",
      "environment": "Final source; local Linux amd64 Docker; exact outer process argv/exit codes in sanitized results JSON",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Ruff SIM117 combined contexts required; final a8 lint passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pyright (a7-types)",
      "environment": "Final source; local Linux amd64 Docker; exact outer process argv/exit codes in sanitized results JSON",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Pillow BinaryIO type adapter needed; final a8 strict types passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" static --tag a8",
      "environment": "Final source; local Linux amd64 Docker; exact outer process argv/exit codes in sanitized results JSON",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Formatting, Ruff and strict Pyright all exited 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" focused --tag a8",
      "environment": "Final source; local Linux amd64 Docker; exact outer process argv/exit codes in sanitized results JSON",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "69 passed; six added avatar resource/security regressions; exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\harness.py\" full --tag a8",
      "environment": "Final source; local Linux amd64 Docker; exact outer process argv/exit codes in sanitized results JSON",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "290 passed; 97.9838% combined coverage against unchanged 90% gate; exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\backend-native-019-20261008\\runtime_phase_a9.py\"",
      "environment": "Final source; local Linux amd64 Docker; exact outer process argv/exit codes in sanitized results JSON",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-file-transfer-019-results.json",
      "reason": "Locally rebuilt runtime passed readiness/isolation/>101MiB recipient hash verification; installed Python source hashes match final working source"
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION.",
    "Production services and live ClamAV configuration were not changed or verified.",
    "Known scanner-size exceptions require the explicitly enabled operator flag and visible recipient labels; they are not clean scans.",
    "Provider part buffers, disk capacity, scan capability and signed metadata integer capacity remain technical constraints.",
    "Reference-aware cleanup for crash-orphan verified candidates and replayed source keys remains a follow-up."
  ]
}
```

## Rollout prerequisites — not applied by this validation

Keep all four application byte-cap/quota values at `0` for the requested instance. Set
`ORBITCHAT_ALLOW_UNSCANNED_LARGE_UPLOADS=true` only for that explicitly approved policy. Before
setting `ORBITCHAT_CLAMAV_LIMITS_VERIFIED=true`, verify effective `StreamMaxLength`, `MaxFileSize`,
`MaxScanSize` and `AlertExceedsMax yes`; mirror the actual byte values into the corresponding
`ORBITCHAT_CLAMAV_*_BYTES` variables. If deliberately configuring 100M/100M/400M, those values
are 104857600/104857600/419430400. Current defaults are not proof of the live configuration.

Mount a UID/GID 10001-writable dedicated disk volume at `/var/lib/orbitchat/upload-spool` and keep
`ORBITCHAT_UPLOAD_SPOOL_DIRECTORY`/`TMPDIR` pointing there. Do not substitute the 16 MiB `/tmp`
tmpfs. No schema migration is needed for the additive scan status. Do not delete historical
objects or apply blanket lifecycle expiration to `verified/`.
