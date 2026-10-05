# PR #121 final migration readiness

**LOCAL_VALIDATION: PASS - Windows 2/2, Arch 2/2, Integration 2/2.**
Validated implementation/source cleanup: `e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7`. All six runs used a clean
committed tree and every process stage exited 0. HOSTED_CI: **NOT USED FOR VALIDATION**.
The final readiness HEAD (including advisory gates/reports) is repeated again before push; its exact source SHA
and exits are recorded in `native/artifacts/final-readiness-reported-20261005/`
and the PR Test Evidence. No previous-SHA PASS substitutes for that final repetition.
No merge, production change, GitHub artifact cleanup or historical host-report deletion occurred.

The operator additionally authorized cleanup of local Docker resources belonging
to the retired TypeScript/Electron client. Exact resource decisions/deletion exits
and post-cleanup readback are retained in
`native/artifacts/docker-legacy-cleanup-20261005/`. Rust/Slint, backend/shared
services, unrelated projects and host reports are protected; no global prune.

## Required parity

Persistent drafts are per-account/conversation, bounded to 8 accounts x 100 scopes
x 4000 Unicode characters with a 24 MiB input limit, atomic saves and unique safe
corruption quarantine. Drafts and quarantines contain plaintext sensitive text at
rest; they are not included in logs/telemetry. OS-held profile locks, immutable
account preference destinations, scoped commands/epochs and logout/avatar/media
cleanup prevent state crossing accounts. Tests cover restart, corruption and stale
async/realtime updates. Profile Message consistently enters a direct-message scope.

Existing admin APIs cover roles/hierarchy/capabilities, member assignment,
channel/category/order/slowmode, timeout/kick/ban/unban/moderator deletion,
protected reasons and bounded filtered/paginated audit. Real Slint actions and a
second native WebSocket verify canonical refresh/revocation and preservation of
unsaved fields. Hidden/modal history/resync does not consume unread state.

PTT uses focused physical keys and exact modifiers, rejects repeat/synthetic
activation and releases immediately on unsafe focus/editor/modal/logout/call
transitions. Device switching uses existing native SDK live-switch methods;
synthetic source/rejoin/failure and mute cleanup are tested. Physical devices are
NOT RUN. Headless keyboard/focus/modal/Escape/labels/disabled/contrast/DPI evidence
is software acceptance; actual screen readers/IME are NOT RUN. Focused native
Wayland integration/permission contracts remain; actual portal consent/frames are
NOT RUN. These hardware limitations alone do not keep the PR draft under the
operator's readiness rule.

## Legacy retirement and runtime audit

The [417-entry final inventory](rust-legacy-inventory-final.csv) records requirement,
replacement, test and deletion decision per original file/test/job. Removed:
259 obsolete physical runtime/test/config/tool files and 18 old CI job sections.
Sixty historical Electron golden PNGs and three generated contract type files
were relocated with source/destination SHA256 verification. Exact old-job/native-job
coverage is in [the CI replacement map](rust-ci-legacy-map.md).

Retained groups have concrete purposes: `client/native` is the canonical Rust/Slint
runtime and tests; `client/contracts/generated` and the pinned generator preserve
shared types; remaining `client/scripts` own fixtures/download/PID checks and
sanitization rejection tests. Minimal npm dependencies support js-yaml/Prettier
and their argparse dependency as developer tools. Docs, historical PNGs and ignored
artifacts/caches preserve evidence. `native/tests/reference` retains only compact
original hashes/names/vectors for [VAD #122](https://github.com/socir9/OrbitChat/issues/122),
[RTC diagnostics #123](https://github.com/socir9/OrbitChat/issues/123) and
[content preview #124](https://github.com/socir9/OrbitChat/issues/124), explicitly
non-blocking follow-ups. Backend/server/contracts/Compose/deployment, MinIO/LiveKit
and relevant security/provenance coverage were preserved.

Both final packages were audited. Electron=NO, React=NO, Vite=NO, Node runtime=NO,
application JavaScript=NO, browser WebRTC=NO, MediaRecorder=NO, HTML audio/video=NO.
Namespace/CRC/dependency/start audits combine with Rust source and actual native
playback/SFU execution; this is not a binary-decompilation claim. Native libwebrtc
is the RTC dependency.

- Windows 1: 1467 files, SHA256 `779721f49dd12dcc0f25d3e434350ecf465663adf36752ad9c76a0f05365f8d9`
- Windows 2: 1467 files, SHA256 `371acf6509a26b0d125c44fd8781e04b165e1eabcd40bbe53b5c0eb4df6d8346`
- Arch 1: 1406 files, SHA256 `6af0fb5793a34e4724157348fb2270b9c29610fa62fdd729edc01fb366f0395a`
- Arch 2: 1406 files, SHA256 `9cadf3db933e0637e87a3c918b389990baa973706374a6454ed21292e9b44bfc`

## Final local matrix

| Target/run    | Result | Exact process exits  | Time      | Actual PCM / distinct RGBA frames |
| ------------- | ------ | -------------------- | --------- | --------------------------------- |
| Windows 1     | PASS   | `[0, 0, 0, 0, 0, 0]` | 1354.093s | 156480 / 62                       |
| Windows 2     | PASS   | `[0, 0, 0, 0, 0, 0]` | 128.657s  | 156480 / 60                       |
| Arch 1        | PASS   | `[0, 0]`             | 649.359s  | 150240 / 59                       |
| Arch 2        | PASS   | `[0, 0]`             | 118.454s  | 150240 / 57                       |
| Integration 1 | PASS   | `[0, 0, 0]`          | 54.048s   | 151680 / 60                       |
| Integration 2 | PASS   | `[0, 0, 0]`          | 52.640s   | 150720 / 61                       |

All six commands/manifests are recorded in Test Evidence below. Windows checks
fmt/check/strict all-target/all-feature Clippy/workspace tests, Slint/headless
runtime/UX/PTT/fonts/tray/notification/updater/security/synthetic media, release
ZIP, fresh extraction/dependency/start and owned API/realtime/private upload/
voice/video/SFU. Arch checks the same native quality/media, makepkg/pacman
install/start/ldd/uninstall, private guest D-Bus/Xvfb, updater interruption/rollback
and actual offscreen CPU Vulkan/WGPU. Integration independently validates Compose,
shared generation, real two-account HTTP/WS/private media/admin/security and both
required SFU lifecycle tests. Ninety distinct standard workspace cases execute;
the two ignored owned-SFU cases run separately as mandatory acceptance, not SKIP.

Windows/Arch workflow and fixture tooling also passed locally: 51 Node + 13 Python
on Windows; 46 Node + 13 Python on Linux with five explicit Windows-only signer
SKIP. actionlint, shell syntax and Python compilation passed. Actual certificate
signing and external repository/environment rules remain unverified. Test failure
and artifact-publication failure are separate gates; no quota workaround deleted
historical artifacts. Native workflow concurrency does not cancel in-progress
feature verification.

## Actual visual inspection

All 33 PNGs from the final compiled Slint UI were opened using `tools.view_image`:
login/chat/profile/settings/dark chat/image/video/audio/calls/notifications/About,
each at 800x600, 1280x800 and 1920x1080. No blocking visual problem was found and
no correction was needed. Synthetic content, text/control fit, intended scroll/
ellipsis and media aspect ratio were inspected. Capture commands/exits/hashes and
per-image manual records: `native/artifacts/visual-final-e4e7d06-20261005/`.

## Remaining limitations and readiness

The operator separately deferred numerical coverage tooling and the historical
85%/complete-critical-branch gate to [#125](https://github.com/socir9/OrbitChat/issues/125).
Rust line/branch coverage is NOT MEASURED. All required behavior/security tests
remain active; counts do not prove percentages. The mandatory shared cross-platform
[RustSec/npm audit](rust-advisory-audit.md) executes in the Arch job, with raw
reports/version/database/source/lock bindings. Development execution passed all
three gates; the final clean HEAD repeats them. The generator's sole HIGH finding
was fixed by updating transitive brace-expansion 2.1.4 to 2.1.7; generated contracts
remain unchanged. RustSec reports 0 vulnerabilities and 3 visible unmaintained
warnings; it does not audit native C/C++ SDK/OS packages.

Software release blockers: none found in the executed required matrix and bounded
review. Post-merge acceptance: operator-controlled physical GPU/devices/Wayland/
OS integration. Actual production Authenticode/updater publication is a separate
release operation and was not performed. External required-status/environment
settings must be reconciled with retired job names by the repository operator.
Optional follow-ups: #122/#123/#124 with the explicit classifications in
[rust-deferred-parity.md](rust-deferred-parity.md).

Ready for review after final HEAD repetition: YES. Merge recommendation for
`integration`: YES, subject to normal review and external repository requirements;
no merge is performed. This does not certify a production signed release.

Preserved development RED/FAIL logs and repairs are in
`pr121-final-migration-plan.md`; historical checkpoints remain historical.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-local-matrix.py windows 1 --series final-readiness-20261005",
      "environment": "Local clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7; Windows Rust/MSVC/private GStreamer or controlled Arch image None; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-readiness-20261005/windows-1/manifest.json",
      "reason": "All process stages exited 0; 1354.093s. Actual API/UI/WS/private media and SFU assertions executed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-local-matrix.py windows 2 --series final-readiness-20261005",
      "environment": "Local clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7; Windows Rust/MSVC/private GStreamer or controlled Arch image None; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-readiness-20261005/windows-2/manifest.json",
      "reason": "All process stages exited 0; 128.657s. Actual API/UI/WS/private media and SFU assertions executed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-local-matrix.py arch 1 --series final-readiness-20261005",
      "environment": "Local clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7; Windows Rust/MSVC/private GStreamer or controlled Arch image sha256:ad3663a4642e97c49032d5a0919e2f6d774a06f983e1b114d7b8487a85a5ed78; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-readiness-20261005/arch-1/manifest.json",
      "reason": "All process stages exited 0; 649.359s. Actual API/UI/WS/private media and SFU assertions executed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-local-matrix.py arch 2 --series final-readiness-20261005",
      "environment": "Local clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7; Windows Rust/MSVC/private GStreamer or controlled Arch image sha256:ad3663a4642e97c49032d5a0919e2f6d774a06f983e1b114d7b8487a85a5ed78; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-readiness-20261005/arch-2/manifest.json",
      "reason": "All process stages exited 0; 118.454s. Actual API/UI/WS/private media and SFU assertions executed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/run-local-matrix.py integration 1 --series final-readiness-20261005",
      "environment": "Local clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7; Windows Rust/MSVC/private GStreamer or controlled Arch image sha256:ad3663a4642e97c49032d5a0919e2f6d774a06f983e1b114d7b8487a85a5ed78; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-readiness-20261005/integration-1/manifest.json",
      "reason": "All process stages exited 0; 54.048s. Actual API/UI/WS/private media and SFU assertions executed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/run-local-matrix.py integration 2 --series final-readiness-20261005",
      "environment": "Local clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7; Windows Rust/MSVC/private GStreamer or controlled Arch image sha256:ad3663a4642e97c49032d5a0919e2f6d774a06f983e1b114d7b8487a85a5ed78; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-readiness-20261005/integration-2/manifest.json",
      "reason": "All process stages exited 0; 52.640s. Actual API/UI/WS/private media and SFU assertions executed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Physical GPU/audio/camera/output/hotplug, host Wayland portal, OS shell/screen-reader/IME acceptance",
      "environment": "Operator-controlled hardware/host desktop; not accessed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - physical/host acceptance unavailable or outside headless authorization",
      "reason": "Headless software, synthetic media and CPU Vulkan do not establish physical acceptance."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Physical GPU/audio/camera/output/hotplug, host Wayland portal, OS shell/screen-reader/IME acceptance",
      "environment": "Operator-controlled hardware/host desktop; not accessed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - physical/host acceptance unavailable or outside headless authorization",
      "reason": "Headless software, synthetic media and CPU Vulkan do not establish physical acceptance."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Open all 33 final Slint PNGs with tools.view_image: 11 views x 800x600/1280x800/1920x1080",
      "environment": "Actual compiled headless Slint software renderer, clean commit e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/visual-final-e4e7d06-20261005/inspection.json",
      "reason": "Every PNG actually opened; no blocking layout issue; intended scrolling/ellipsis and media aspect ratio checked."
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION; no workflow dispatch/retry, hosted builds or artifact deletion.",
    "Physical Intel/Linux GPU, microphone/output/camera/hotplug, OS shell, screen readers/IME and host Wayland portal: NOT RUN.",
    "Actual Authenticode certificate release, production updater trust/feed and external branch-protection/protected signing environment settings not verified locally.",
    "Manual sensitivity/VAD #122, detailed RTC diagnostics #123 and notification preview #124 explicitly deferred; not migration release blockers.",
    "Local artifacts are retained on the operator machine; they are not claimed uploaded or certified by hosted CI."
  ]
}
```
