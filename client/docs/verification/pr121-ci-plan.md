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
- [ ] Execute local checks and hosted final matrix; update the three requested reports.
- [ ] Publish reviewable commits to PR #121 and report final head/status while draft.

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
