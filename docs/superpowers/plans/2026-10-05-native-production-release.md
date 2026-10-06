# Native production release implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete the existing Rust/Slint release/updater flow, verify actual N→N+1 and recovery locally, then merge PR #121 into integration if software acceptance passes.

**Architecture:** Keep schema-2 Ed25519 metadata, embedded trust, capability-based transactions and the independent helper. Extend the existing unsigned/sign/verify/repack boundary with fail-closed local production tooling and immutable feed publication; do not create an alternate updater.

**Tech Stack:** Rust/Slint, existing update-core/update-helper, Windows Authenticode/SignTool, PowerShell, local Arch/pacman/Compose, existing Node crypto for temporary fixture keys only.

**Spec:** User attachment `398b6a42-0050-4857-a989-5e2cc2c561e8/Wklejony tekst.txt`; user subsequently confirmed production signing credentials are unavailable.

## Global constraints

- Base: 08e188910590003c3771278eebdec4d235fdb720; canonical client remains Rust/Slint.
- No production PFX/private key/password in source, artifacts, arguments or logs. No substitute/self-signed production PFX.
- Production signature/publication must fail when credentials, trusted signer, timestamp or public trust are missing.
- Metadata schema 2, Ed25519 SPKI, HTTPS same origin/path prefix, bounded bytes/hashes and monotonic version floor remain.
- Fixture trust is explicit, compile-time and cannot pass production publication. TLS fixture secrets live only in owned temporary storage.
- Headless actual app/helper tests only; no host GUI/media/notifications/portal or unrelated production changes.
- Windows×2, Arch×2, Integration×2 on the exact final committed/pushed HEAD; hosted CI excluded from validation.
- Merge only PR #121 to integration, expected HEAD bound; no main merge. Close only actually completed own tracking issues.

## Review focus

- A new app must acquire its profile and acknowledge usable startup before a transaction is Complete; otherwise restore the old version.
- Distinct profiles must not concurrently replace one installation; lock-file contention preserves both packages.
- Candidate app/helper identity and trust must be checked before execution; a corrupt or unsigned production package cannot publish/install.
- Recovery/cleanup must operate only on recognized owned states, never recursively delete unknown operator files or follow links.
- Immutable release objects precede an atomically published signed pointer; stale versions, manifest substitution and concurrent publishers cannot silently win.

### Task 1: Actual lifecycle, serialization, recovery and N/N+1 acceptance

**Ownership:** Runtime worker owns update-core install/store/download/fs/pacman modules and tests, update-helper source/tests, rust/updater.rs, headless updater entry/main lifecycle and the actual-update E2E harness. Root owns config/build/publication/signing modules; coordinate interfaces before overlapping edits.

- [x] Reproduce restart/profile ordering, complete-before-restart and candidate-helper gaps with regression tests.
- [x] Add install-scoped serialization, bounded process output, real readiness acknowledgment and restart after owner/profile shutdown.
- [x] Keep transactions recoverable until real new startup succeeds; verify helper version/trust identity as well as app health.
- [x] Add recognized interruption discovery/recovery and bounded owned cleanup while retaining at least the verified previous installation and sanitized failure evidence.
- [ ] Build genuine complete native N=0.1.0 and N+1=0.1.1 app/helper packages in isolated snapshots with explicit fixture public trust.
- [ ] Drive actual offscreen Slint controller→normal helper check/download/handoff→actual restart, without stubs or runtime trust overrides.
- [ ] Execute valid update, altered artifact/hash/signature, unavailable feed, incomplete stage, held Windows files, helper/startup failure, interruption and rollback; save exact exits/versions/hashes/journal/readiness.

### Task 2: One release authority and atomic publication

**Ownership:** Root owns update-core config/build/authority module, new release-only tool using existing core schema, signing/provenance/repack/package scripts, workflow static logic and docs.

**Interfaces:** Public build config selects `development`, `fixture` or `production`; default remains disabled development. `config::embedded()` still returns the existing Trust. `config::profile()` identifies fixture builds. `authority::verify_windows_package(root: &Path) -> Result<()>` enforces embedded production publisher policy; fixture acceptance is explicitly labelled and rejected by production publisher.

- [x] Add validated compile-time public trust input; production requires HTTPS/source/keys and Windows publisher policy. No runtime feed/key override.
- [x] Make package filenames, native inventory and PKGBUILD version derive from actual app/helper build identity; preserve managed-file integrity after signing.
- [x] Implement local Authenticode signing/verification with SHA256/RFC3161, OS trust, valid signing certificate, exact publisher policy and safe secret handling. Keep credential isolation in the existing workflow.
- [ ] Add missing/invalid/expired/untrusted/timestamp/unsigned negative gates using real OS verification where possible; do not claim actual production signing without material.
- [x] Implement metadata generation/verification using update-core canonical JSON/Ed25519/schema; bind version/URLs/size/SHA256/SHA512 to final packaged bytes.
- [x] Publish immutable release/versioned rollback metadata first, then atomic signed current metadata under an exclusively locked HTTPS feed root. Reject production fixture builds and missing Authenticode trust.
- [x] Validate interrupted/stale/concurrent publication and rollback metadata freshness with local controlled feed; no live unsigned publication.

### Task 3: Final review, docs, exact-HEAD matrix and merge

- [x] Independent security review of all updater/release changes; fix demonstrated findings before final freeze.
- [x] Document public config, secrets providers, certificate/key rotation, timestamps, publication, recovery, emergency procedure and exact remaining certificate blocker.
- [ ] Commit with Test-Evidence trailer, run all six existing matrix commands plus actual update E2E on that clean HEAD, preserve failed attempts.
- [ ] Push completed commits; update/read back PR #121 and related issue checklists with exact local evidence. Do not wait for hosted CI.
- [ ] Merge with expectedHeadSha only after all required software tests pass and target is integration; read back merged flag/merge commit/integration HEAD.
- [ ] Close completed own trackers with evidence comments; leave #122–#125 open and preserve unexecuted hardware/credential limitations.

## Source freeze checkpoint

Implementation and focused tests are complete; final independent review and
clean-source final E2E/matrix/merge remain required. Production credentials are
explicitly unavailable; actual PFX/TSA/live publication acceptance is external,
never replaced by a fixture certificate. Historical failed E2E attempts remain
in local artifacts; final acceptance uses the frozen source and recorded HEAD.
