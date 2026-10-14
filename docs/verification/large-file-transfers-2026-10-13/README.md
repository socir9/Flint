# Local execution artifacts

JSON receipts preserve actual child-process exit codes, commands and timestamps.
They are `local-process` evidence, not GitHub Actions results. Historical FAILs
are retained; the parent report explains fixes and remaining formatting debt.
The structured `test-evidence.json` is a self-reported index of these receipts.

The final authoritative checks are `backend-full-final.json`,
`rust-workspace-final.json`, `real-rust-api-minio-final.json`,
`final-static-contract-migrations.json`, `production-example-config.json`, and
`rust-transfer-format-edition2021.json`. Android metadata validation proves only
manifest/lock consistency. Timing JSON measures process duration, not test counts.

Benchmark scripts record synthetic guard workload, Redis pause and actual 16 MiB
storage transfers. `transfer-measurements-data.json` is actual benchmark output.
Guard/outbox measurements are recorded in the parent report with scope limits.
To reproduce the before outbox comparison, load the publisher from base feca855;
the supplied current script otherwise measures the after implementation.

The original environment used local prepared images, read-only source/test binds
and a Compose override; absolute work paths in receipts identify that environment.
`rust-run.sh` documents its headless Docker invocation. Recreate these mounts or
use the repository's normal test image for another machine. No raw request logs,
credentials, cookies, signed URLs, production data or native-device claims are
included. Full coverage summary is in `backend-coverage-totals.json`.

The two independent static reviews are recorded in `review.md`; neither reviewer
claimed to execute test suites. Reviewed patch checksum matches the committed
source candidate; adding this evidence does not change runtime behavior.
