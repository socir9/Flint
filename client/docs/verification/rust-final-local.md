# Historical PR #121 P9–P11 local acceptance — 2026-10-05

This checkpoint predates the final migration readiness phase. Current evidence is in [rust-final-coverage.md](rust-final-coverage.md); do not reuse these results as acceptance for another SHA.

**LOCAL_VALIDATION: PASS — Windows 2/2, Arch 2/2, Integration 2/2.**
Validated code/tree: `df91dd8087708869cd14fdd410205aeba2d0e9b5`. Subsequent report-only edits do not change the
validated executable, packaging, workflow or test source. All active validation
was local. PR #121 remains DRAFT; no merge or production operation was performed.

**HOSTED_CI: AUTO-TRIGGERED, NOT USED AS VALIDATION SOURCE.** No manual workflow
was dispatched/retried, no hosted runner was used as a build machine, and no
historical GitHub artifact was removed. Historical hosted failures are separate.

## Final matrix

| Platform    | Run 1                  | Run 2                  | Executed scope                                                                                                                                                                                                         |
| ----------- | ---------------------- | ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows     | PASS · 67.844 s        | PASS · 65.687 s        | fmt/check/clippy, 62 Rust tests, native UI/UX/fonts/tray/notification/updater, Release, ZIP, fresh extraction/start, 58-DLL/import closure, standalone helper, synthetic media, two-account API/WS/private uploads/RTC |
| Arch        | PASS · 95.656 s        | PASS · 93.672 s        | same quality/native checks, makepkg/pacman, install/start/uninstall, owned updater rollback fixture, private D-Bus/Xvfb protocols, CPU WGPU, ldd, two-account API/RTC/live Slint UI                                    |
| Integration | PASS · 9/9 · 120.688 s | PASS · 9/9 · 101.703 s | Compose validation and retained two-account HTTP/WS/storage/refresh/media/moderation/permissions/order/unread scenarios                                                                                                |

The canonical matrix also runs 3 native theme/contrast checks and 3 exact-owner
fixture-network cleanup guards. The extra Arch updater transaction test is
explicitly enabled in a fresh owned container, not silently counted from an ignore.
All pass decisions derive from process exit codes in the individual manifests.

Actual SFU receiver assertions:

| Platform/run | Nonzero decoded PCM samples | Distinct decoded video frames |
| ------------ | --------------------------: | ----------------------------: |
| Windows 1    |                      151680 |                            51 |
| Windows 2    |                      155520 |                            61 |
| Arch 1       |                      150240 |                            60 |
| Arch 2       |                      151200 |                            61 |

Artifact root: `client/native/artifacts/final-20261005-networkfix/`. Every run has
its own manifest, logs and native package/evidence copy. Package archives and
failed earlier attempts remain preserved. Exact wrapper commands are below;
inner commands/results are in `verification.json`, `arch-verification.json` and
process manifests within each run's copied evidence.

## U01–U13 and P9/P10

U01 avatars, U02 composer/focus, U03 voice notes, U04 About, U05 notification PCM,
U06 neutral theme, U07 image preview, U08 video, U09 profile/X, U10 audio player,
U11 pins, U13 24-hour clock: **PASS in the executed native headless/synthetic scope**.
U12: **PASS for the requested local Release measurements** — 27 workloads per OS,
nine scenarios × three fresh processes × ten seconds; see
[rust-performance.md](rust-performance.md). There is no faster/lighter-than-Electron
claim. Windows working set/private commit and Linux RSS/PSS/private resident are
labelled distinctly. GPU performance is N/A for that software-rendering workload.

Native tray, notification adapters, emoji/fonts, keyboard/focus/Escape and DPI are
implemented with the actual Slint evidence in [rust-p9-p11.md](rust-p9-p11.md).
Linux notification/tray protocols additionally pass on private D-Bus/Xvfb. Physical
Windows shell/assistive-technology/IME behavior is not established by those tests.

P10 signed metadata/public trust, size and both hashes, version floor, safe staging,
interruption, archive/reparse/link rejection, rollback and platform handoff pass
local native tests. The independent helper ships in both packages. Root-owned Arch
transactions retain pacman signature/dependency/lock policy. A reproduced Linux
`(deleted)` restart-path bug was fixed; gpu/software renderer choice survives
restart. UI confirmation/work guards and cancellation pass. There is no configured
production update feed/key, real update publication or host GUI restart test.
See [rust-updater.md](rust-updater.md) for exact security and fixture evidence.

## Package runtime closure

Both final packages contain Rust executables, native libraries/resources and
notices. No application `.js/.mjs/.cjs/.ts/.tsx/.jsx`, `.node`, `.asar`, Python
runtime payload, Node/Electron/Chromium executable is present. The Windows ZIP CRC,
managed-file SHA256 inventory, all normal/delay PE imports and standalone helper
start passed. Arch installed-binary ldd and executable/desktop-entry/notices passed.
Browser WebRTC, MediaRecorder and HTML audio/video are not the native media path;
real GStreamer/libwebrtc/Slint work was executed. Development Node/Python tools and
retained reference tests are outside production runtime.

- Windows ZIP SHA256: `7dd1a45965cb4b0a8ac1c893680034fccbe2b1f2c10e95be7426052ead00a51a`.
- Arch pacman SHA256: `5d3b8bba59e664f4d65f382ef6e6337043c4aeb29d8e2aaaafad9773587cfb92`.
- Machine audits: `windows-runtime-audit.json`, `arch-runtime-audit.json` under the final artifact root.

## Legacy and limits

23 replaced Slint/TypeScript runtime/tooling files and that prototype's npm runtime
manifest/lock/dependencies were removed after the coverage map was committed.
The durable-draft implementation/reference test was relocated and passes. Native
Rust drafts remain account/scoped in memory; this reference is not native persistence
proof. All ignored node_modules/dist and historical artifacts were preserved.

The four Electron packaging-only jobs removed in the preceding checkpoint remain
retired. No additional Electron/React job was removed in this continuation where
required Rust equivalence was incomplete. Remaining runtime/test/config/dependency
files support those reference gates. The complete OLD -> replacement -> local test
-> equivalence/SAFE TO DELETE map is [rust-ci-legacy-map.md](rust-ci-legacy-map.md).
Remaining cases include profile exclusivity, durable drafts, broader moderation/UI,
PTT/device switching, installed Wayland portal and protected Authenticode signing.
Backend, server tests, Compose, MinIO, LiveKit, ClamAV, shared contracts, deployments
and relevant security gates were preserved.

Intel Windows, physical Linux GPU, physical microphone/camera/output, hotplug,
host Wayland portal/PipeWire sharing and real assistive/IME consumers: **NOT RUN**.
Software/synthetic evidence does not establish those hardware/platform behaviors.
No production restart/migration/Caddy/firewall/router change was made.

An earlier final Arch attempt failed while creating a backend network: Docker's
predefined subnet pools were exhausted by retained empty fixture networks. Client
checks/package startup had passed. Exact owned empty-network cleanup was added,
with active/foreign guards, while preserving containers/volumes/reports. All six
matrices then passed from `df91dd8087708869cd14fdd410205aeba2d0e9b5`. Earlier PASS/FAIL records remain in
`artifacts/final-20261005/`. This was local infrastructure, not GitHub artifact quota.

PR #121: **DRAFT**, ready to mark Ready **NO**, merge recommendation **NO** while
the explicitly retained broader parity/platform/signing acceptance remains open.
This report proves the bounded local matrix; it does not erase remaining requirements.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py ; python client/native/scripts/prepare-ci-artifact.py arch",
      "environment": "Owned local Arch/Docker or isolated Integration Compose fixture; run 1; validated code df91dd8087708869cd14fdd410205aeba2d0e9b5; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/arch-1/manifest.json",
      "reason": "Every process stage exited 0; elapsed 95.656 seconds. Native quality/package/start/API/media assertions passed; detailed inner evidence is retained."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py ; python client/native/scripts/prepare-ci-artifact.py arch",
      "environment": "Owned local Arch/Docker or isolated Integration Compose fixture; run 2; validated code df91dd8087708869cd14fdd410205aeba2d0e9b5; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/arch-2/manifest.json",
      "reason": "Every process stage exited 0; elapsed 93.672 seconds. Native quality/package/start/API/media assertions passed; detailed inner evidence is retained."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run I:\\orbi chat\\.worktrees\\slint-rust-client\\client\\native\\artifacts\\final-20261005-networkfix\\integration-1\\integration-process.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Owned local Arch/Docker or isolated Integration Compose fixture; run 1; validated code df91dd8087708869cd14fdd410205aeba2d0e9b5; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/integration-1/manifest.json",
      "reason": "Every process stage exited 0; elapsed 120.688 seconds. 9/9 retained integration scenarios passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run I:\\orbi chat\\.worktrees\\slint-rust-client\\client\\native\\artifacts\\final-20261005-networkfix\\integration-2\\integration-process.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Owned local Arch/Docker or isolated Integration Compose fixture; run 2; validated code df91dd8087708869cd14fdd410205aeba2d0e9b5; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/integration-2/manifest.json",
      "reason": "Every process stage exited 0; elapsed 101.703 seconds. 9/9 retained integration scenarios passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust.json -- pwsh -NoProfile -File scripts/verify-windows.ps1 ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust-package.json -- python scripts/package.py windows ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust-portable.json -- python scripts/verify-windows-package.py ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust-api.json -- pwsh -NoProfile -File scripts/verify-windows-api.ps1 ; python scripts/prepare-ci-artifact.py windows",
      "environment": "Local Windows Rust/MSVC/GStreamer; run 1; validated code df91dd8087708869cd14fdd410205aeba2d0e9b5; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/windows-1/manifest.json",
      "reason": "Every process stage exited 0; elapsed 67.844 seconds. Native quality/package/start/API/media assertions passed; detailed inner evidence is retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust.json -- pwsh -NoProfile -File scripts/verify-windows.ps1 ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust-package.json -- python scripts/package.py windows ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust-portable.json -- python scripts/verify-windows-package.py ; node I:\\orbi chat\\.worktrees\\slint-rust-client\\.github\\scripts\\test-evidence.mjs run artifacts/evidence/windows-rust-api.json -- pwsh -NoProfile -File scripts/verify-windows-api.ps1 ; python scripts/prepare-ci-artifact.py windows",
      "environment": "Local Windows Rust/MSVC/GStreamer; run 2; validated code df91dd8087708869cd14fdd410205aeba2d0e9b5; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/windows-2/manifest.json",
      "reason": "Every process stage exited 0; elapsed 65.687 seconds. Native quality/package/start/API/media assertions passed; detailed inner evidence is retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/artifacts/p9-20261004/f-package-runtime-audit.py",
      "environment": "Actual run-2 package, local native tools/owned Arch container",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/windows-runtime-audit.json",
      "reason": "No application JS/Node/Electron/React/Vite/browser-media runtime payload; actual native executables and media paths verified."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/artifacts/p9-20261004/f-package-runtime-audit.py",
      "environment": "Actual run-2 package, local native tools/owned Arch container",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/arch-runtime-audit.json",
      "reason": "No application JS/Node/Electron/React/Vite/browser-media runtime payload; actual native executables and media paths verified."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Physical GPU/device/host desktop/assistive/IME acceptance",
      "environment": "Operator-controlled hardware and host desktop; not accessed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - physical acceptance not authorized in this task",
      "reason": "No physical devices or host screen/shell are inferred from headless/synthetic passes."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Physical GPU/device/host desktop/assistive/IME acceptance",
      "environment": "Operator-controlled hardware and host desktop; not accessed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - physical acceptance not authorized in this task",
      "reason": "No physical devices or host screen/shell are inferred from headless/synthetic passes."
    }
  ],
  "limitations": [
    "Remaining legacy NO rows are retained; no full parity or signed-production-release claim.",
    "Only local process results validate this continuation; no hosted CI dispatch/retry or artifact cleanup.",
    "Release measurements have explicitly different OS memory categories and exclude services/peer/VM/physical compositor.",
    "Production source and signing keys are not configured; no real update or production operation occurred."
  ]
}
```
