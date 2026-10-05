# PR #121 explicitly deferred behavior

## Quantitative coverage quality follow-up

The operator separately ruled that native coverage measurement and the historical
85%/complete-critical-branch numerical gate are **POST-MERGE QUALITY**, not a
PR #121 blocker: [#125](https://github.com/socir9/OrbitChat/issues/125). It requires
pinned Cargo tooling, actual line/branch reports, a defined target (historical 85%
as the starting requirement), complete critical-module branches and later truthful
local/CI evidence. Current quantitative Rust coverage: **NOT MEASURED**.
Test counts never establish percentage or complete branch coverage.

All required auth/session/logout, isolation, reconnect/dedup, attachments, updater
verification/rollback, media lifecycle/call cleanup and permission/security failure
tests remain. No test was weakened or removed to bypass a coverage gate.
Unfiltered RustSec and retained npm-tool advisory audits remain required before
Ready; [actual audit evidence](rust-advisory-audit.md) is distinct from licenses.

The operator classified the following on 2026-10-05. These are not release blockers and do not justify retaining the React/Electron application. They are not presented as native coverage equivalence or PASS.

| Behavior                     | Classification                         | Preserved requirement                                                                                                                                                      | Follow-up                                              |
| ---------------------------- | -------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Manual sensitivity/VAD       | POST-MERGE FEATURE                     | Threshold 0.01–0.5, automatic noise floor, two-sample attack/five-sample release, account-owned preferences, mute/PTT precedence, synthetic PCM evidence                   | [#122](https://github.com/socir9/OrbitChat/issues/122) |
| Detailed RTC statistics      | POST-MERGE DIAGNOSTICS                 | Missing versus zero, finite RTT/loss/jitter/bitrate, codec/frame dimensions, bounded active-call polling, reset on call/account changes, no address/port/candidate details | [#123](https://github.com/socir9/OrbitChat/issues/123) |
| Notification content preview | POST-MERGE OPTIONAL UX/PRIVACY FEATURE | Disabled by default, explicit per-account opt-in, bounded sanitized text, focus/mute/DND/epoch gates, safe OS encoding and cleanup                                         | [#124](https://github.com/socir9/OrbitChat/issues/124) |

The compact specification/fixtures are `client/native/tests/reference/deferred-behaviors.json`. The original test names and hashes preserve provenance without retaining the browser runtime or inactive TS dependency trees. Locally explored standalone VAD/text formatting tests are historical development experiments; their unintegrated implementation was removed after this scope decision. Default native OS notifications continue to contain no private content.
