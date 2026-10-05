# Native dependency advisory acceptance

The shared Arch job audits the entire cross-platform Cargo.lock, including Windows,
Linux, runtime, build and dev dependencies. Windows quality does not duplicate the
same platform-neutral lock scan. `verify-arch.sh` invokes `audit-dependencies.py`
before native quality/build/package; the outer native process fails on every
nonzero exit. RustSec target/severity/ignore filters are rejected; unsound warnings
are denied and the complete informational warning selection is required.
Both retained npm locks are audited with dev included and high/critical gating.
Network/database errors and incomplete reports cannot become PASS.

Actual local development execution (2026-10-05): cargo-audit 0.22.2, npm 12.2.0;
all three processes exited 0. RustSec database commit
`ef6173cbc5c50ec8166f9a5b28f07834144373ee`, 1290 advisories, 854 lock entries,
0 reported vulnerabilities. Three **unmaintained** warnings remain visible:
bincode 2.0.1 / RUSTSEC-2025-0141, paste 1.0.15 / RUSTSEC-2024-0436,
ttf-parser 0.25.1 / RUSTSEC-2026-0192. This is not a claim of zero advisories.
Neither npm lock reports vulnerabilities after the bounded generator fix.

The initial generator audit exited 1: transitive brace-expansion 2.1.4 had a HIGH
DoS advisory. Updating only that lock entry to 2.1.7 passed the audit and canonical
generated-contract check. [GitHub advisory](https://github.com/advisories/GHSA-qhr7-859c-m2p7)
and [RustSec tool documentation](https://github.com/rustsec/rustsec/blob/main/cargo-audit/README.md)
describe the upstream finding and auditor boundary. No automatic audit-fix or ignore
exception was used.

Audit manifests bind command, actual exit, source HEAD, lock SHA256, tool version
and raw report. Artifact staging requires exactly the three expected reports with
current source/lock identities. Final clean-HEAD Arch runs repeat this gate; their
packages retain `dependency-audit-manifest.json` and all three JSON reports.
The final repeated receipts are under
`client/native/artifacts/final-readiness-reported-20261005/arch-{1,2}/`.
Reports are local artifacts, not claimed published by hosted CI.

Preserved logs: `rustsec-discovery-20261005.log` (mount-root cache error),
`rustsec-discovery-2-20261005.log` (actual audit 0),
`npm-contract-audit-discovery-20261005.json` (HIGH / exit 1),
`dependency-audit-gate-green-20261005.log` (first fixture cache failure),
`dependency-audit-gate-green-2-20261005.log` (all three actual exits 0),
`dependency-audit-validation-red/green-20261005.log` and
`dependency-audit-filter-red/green-20261005.log` (fail-closed regressions).
The first cache failure was repaired with a repository subdirectory under an owned
cache path; historical logs and data were preserved.

RustSec/npm do not certify bundled GStreamer/libwebrtc C/C++ SDKs or OS packages.
Those still have native dependency/runtime inventories and update provenance;
license inventories are not vulnerability or legal certification.
Quantitative line/branch coverage remains NOT MEASURED and is operator-deferred
to [#125](https://github.com/socir9/OrbitChat/issues/125); required behavioral tests
remain active. No hosted validation, production signing or merge occurred.
