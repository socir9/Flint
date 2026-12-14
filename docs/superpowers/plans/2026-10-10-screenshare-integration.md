# ScreenShare Integration Implementation Plan

> **For agentic workers:** Use superpowers:subagent-driven-development or superpowers:executing-plans. Finish authorized implementation, review, merge and publication.

**Goal:** Connect the supplied ScreenShare UI to the existing backend and deliver version 0.2.0 through GitHub integration and the deployed updater.

**Architecture:** Shared authenticated backend state feeds the supplied login/chat hooks through workers and cached events. Reuse audited HTTP/realtime and updater primitives; backend remains unchanged. Packaging preserves old updater compatibility.

**Tech Stack:** Rust, Slint 1.18.1, reqwest, Tokio, authenticated WebSocket, existing LiveKit and signed schema-2 update protocol.

**Spec:** ../specs/2026-10-10-screenshare-integration.md

## Global Constraints

- ScreenShare display name; version 0.2.0; existing backend API/event contract.
- No password/token logging, plaintext persisted sessions, visible host GUI or host media.
- Preserve historical releases, backend and data; merge only to integration.
- Exact executable checks and process-derived evidence for Windows/Linux.

## Review Focus

- Session replacement/logout during queued work must not leak another account's data.
- Reconnect, refresh, duplicates, nonce reconciliation and failed sends preserve correctness.
- UUID mapping, streamed attachments and malicious remote paths remain authorized and bounded.
- Signed update compatibility, rollback and readiness remain valid after branding change.
- Platform-specific dialogs/processes must compile and tests remain headless.

## Tasks

- [ ] Baseline supplied code on Windows; fix actual portability failures and establish headless Linux environment.
- [ ] Implement backend/session adapter under screenshare/src/backend; integrate login, profiles, friends, DM/message mutations and attachments.
- [ ] Connect realtime and call state/media grants through worker events; remove production demo behavior.
- [ ] Implement trusted updater and package compatibility (dedicated updater worker ownership).
- [ ] Run behavioral transport/UI tests, unit/contract checks, builds and package verification; record exact evidence and limitations.
- [ ] Independent review; fix material findings; create PR and merge to integration.
- [ ] Build/sign exact reviewed source; publish immutable packages and signed manifest, preserve rollback, verify public readback.
