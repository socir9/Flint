# PR 121 native CI repair plan (client-owned)

> Execute inline with superpowers:executing-plans. No subagents or new product features.

**Goal:** Establish truthful Windows/Arch native build, test, package and service
acceptance, then retire only legacy gates with equivalent required coverage.

**Architecture:** Keep the existing process evidence wrapper and GitHub API evidence
verifier. Build only the shipped Rust feature set by default. Use owned synthetic
backend fixtures and separate test outcomes from artifact publication outcomes.

**Tech stack:** Rust/Slint, GStreamer/LiveKit, Python/Node test orchestration,
GitHub Actions, disposable Compose and Arch containers.

**Spec:** User's PR #121-only CI task; requirements survive implementation changes.

**Current execution policy (2026-10-04):** All active compilation, packaging,
runtime and integration validation is local. Do not dispatch/retry workflows or
push to probe CI. Historical hosted results are diagnostic history only. A push
of locally verified work may automatically trigger CI; do not wait for it or use
it to determine local PASS/FAIL. Keep PR #121 draft.

## Constraints

- Keep PR #121 draft; do not merge, touch production, or delete historical artifacts.
- Preserve backend workflows, server tests, Compose validation and API security coverage.
- No visible host GUI, media device, screen capture or notification access.
- Preserve the original checkout and all historical local evidence.
- Record commands, exit codes, hosted identities, quota failures and missing coverage.

## Tasks

- [x] Diagnose completed Integration/Windows jobs and the Arch check-run annotation.
- [x] Reduce native build duplication and disk use; retain canonical quality checks.
- [x] Run native Windows and Arch packaged startup and synthetic API/RTC acceptance locally.
- [x] Repair the legacy integration fixture's production-mode/loopback mismatch without
      weakening production HTTPS validation or removing existing service tests.
- [x] Map all legacy jobs and signing jobs; retire only equivalent implementation gates.
- [x] Update evidence policy/contracts and preserve fail-closed artifact verification.
- [x] Complete and repeat the local Windows/Arch and service matrix; update the
      three requested reports. Hosted final-matrix execution is superseded by
      the user's local-only instruction, not silently marked PASS.
- [x] Prepare locally verified, reviewable changes for PR #121; publish the final
      head/status in its draft description and task handoff without waiting for CI.

## Root causes established before changes

- Integration run 37173127100/job 111350014128: the Docker image invokes production
  Vite build against HTTP loopback and fails `Production API URLs must use HTTPS`
  before service tests start. The subsequent artifact quota error is separate.
- Client run 37173127150/job 111350014283: default checks and 22 Rust tests pass;
  repeated optional-feature checks plus a cold release build exceed the 60-minute
  job limit. Packaging/startup are skipped. Artifact upload also hits quota.
- Arch job 111350014384: GitHub check-run annotation reports runner
  `System.IO.IOException: No space left on device` in its Worker diagnostic log.
  It cannot flush final step metadata/logs; those APIs do not identify a test failure.

## Review focus

No artifact upload failure can promote an incomplete test to PASS. Optional feature
builds remain opt-in and are not represented as shipped configurations. A Rust
fixture must assert decoded media, not just tokens or track publication. Accessibility,
signed updater, physical GPU and installed Wayland coverage remain explicit gaps
unless equivalent tests actually execute.

## Local-only continuation ledger

- Ruling: reuse the existing native and real-service verification scripts, with
  local process manifests and persistent Docker Cargo volumes. No product or
  workflow behavior changes are needed to execute the requested matrix locally.
- Verified clean worktree/head `05a7f1b89e66ca01408d8d9afa93e1b9ca2ef96b`, no active
  task build containers, and the two previously owned `orbitchat-rust-ci-*` volumes.
- Preserved earlier packages/manifests/screenshots before refreshing generated
  paths; the new run owns `client/native/artifacts/local-validation/20261004T144945Z`.
- Read-only historical job `111449699143`: total 46m12s; actual native matrix
  43m; artifact quota and cache tar permission failures are separate. These
  historical results do not validate this local continuation.
- Local Arch matrix exited 0 in 81.187s including image-cache check and package
  staging. A second complete Arch run with fresh services passed in 91.047s.
- Independent local service integration passed 9/9 in 202.687s including build and
  cleanup; Compose config, 53 evidence/contracts tests, static actionlint and 27
  retained Windows updater tests passed. Service integration repeated 9/9 in
  128.750s with successful owned-resource cleanup.
- Native Windows passed all four suites in 551.156s, then 55.922s with warm cache;
  22 Rust/3 theme tests, 58-DLL extracted ZIP runtime, private playback and actual
  SFU PCM/frame assertions. Fresh AMD offscreen Vulkan also passed. No product or
  workflow edits were needed; final changes document local execution and policy.
