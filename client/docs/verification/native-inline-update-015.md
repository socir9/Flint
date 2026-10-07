# Native inline cards and explicit update chain 0.1.5

Complete candidate local checks PASS: Windows and Arch 10/10 commands each, both two-account HTTP/WebSocket/private media integrations, actual LiveKit PCM/video receivers, and unfiltered dependency audit. Library85 passed/2 ignored, main15 passed/1 ignored on both platforms; child process output is not double-counted.

Video attachments show real protected-file poster frames and persistent in-message controls; poster decode uses fake audio, bounded file/cache/time and epoch cancellation. Audio shows its controls before Play. Real pointer seek/volume gestures and subsequent clock/model updates/reuse passed. No default playback action opens a modal or another window.

Update and restart is one explicit flow through download, verification, preparation and controlled restart. Check is check-only; background downloads have no restart intent. Synchronous user-work notifications, observed-work latch and final readiness ACK prevent interrupted flows from resuming automatically. Signed metadata/freshness/hash checks, independent helper and startup rollback are unchanged. Review findings about slider bindings and short-lived work were fixed before validation. The [Slint binding specification](https://docs.slint.dev/latest/docs/slint/reference/language/bindings/) explains why writable slider state is separate from immutable input expressions.

Actual media counts: {"Windows": {"pcm_samples": 154080, "video_frames": 42, "distinct_hashes": 42}, "Linux": {"pcm_samples": 155520, "video_frames": 38, "distinct_hashes": 38}}. All sources/accounts are synthetic; no host devices or visible GUI.

Earlier final-phase failures are retained: Clippy test-helper lint; missing git/source-SHA audit environment; unsupported integration --output argument; Docker address-pool exhaustion in first Windows fixture. Final corrected commands exited0. No historical networks/artifacts/volumes were pruned.

Code was checked before commit; 13 LF-normalized native input hashes in [the result index](native-inline-update-015-results.json) will be reconciled with the clean committed source. Release/publication is not claimed at this capture.

![Windows persistent card render](../images/inline-update-015/windows-chat-media-posters.png)

![Arch persistent card render](../images/inline-update-015/arch-chat-media-posters.png)

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('fmt','--all','--','--check')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--workspace','--locked','--no-default-features','--features','desktop,media','--','--test-threads=1')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('build','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-ui')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-media')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-updater')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\inline-media-015\\windows-chat-media-posters.png','1280','900','chat-media-posters')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\inline-media-015\\windows-chat-attachments.png','1280','900','chat-attachments')\"",
      "environment": "Local Windows MSVC/GStreamer, desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local cargo fmt --all -- --check",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local cargo check --workspace --locked",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local cargo test --workspace --locked -- --test-threads=1",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local cargo build --workspace --locked",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-015-local /build/debug/orbitchat --verify-ui",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local /build/debug/orbitchat --verify-media",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local /build/debug/orbitchat --verify-updater",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-015-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/inline-media-015/arch-chat-media-posters.png 1280 900 chat-media-posters",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-015-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/inline-media-015/arch-chat-attachments.png 1280 900 chat-attachments",
      "environment": "Owned local Arch Docker, default GPU/media; offscreen software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/verify-ci-backend.py --profile debug --image orbitchat-015-fixture:local",
      "environment": "Owned local Compose/Arch, two accounts and actual synthetic PCM/video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\start-test-backend.py\" --output \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\inline-media-015\\windows-integration-a2\" --rtc-bind-ip 192.168.1.9 --wait",
      "environment": "Native Windows against owned Docker fixture; private RTC, localhost API/storage",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-api','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\inline-media-015\\windows-integration-a2\\owner.json')\"",
      "environment": "Native Windows against owned Docker fixture; private RTC, localhost API/storage",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-live-ui','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\inline-media-015\\windows-integration-a2\\owner.json')\"",
      "environment": "Native Windows against owned Docker fixture; private RTC, localhost API/storage",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "cargo-audit audit --file /workspace/client/native/Cargo.lock --db /cargo/advisory-db/repository --deny unsound --json",
      "environment": "Owned Arch; unfiltered RustSec/retained npm audits",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "npm audit --prefix /workspace/client --package-lock-only --include=dev --audit-level=high --json",
      "environment": "Owned Arch; unfiltered RustSec/retained npm audits",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "npm audit --prefix /workspace/client/scripts/contract-generator --package-lock-only --include=dev --audit-level=high --json",
      "environment": "Owned Arch; unfiltered RustSec/retained npm audits",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Earlier final-phase attempt, retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 1,
      "reason": "Clippy rejected a constant chunks_exact test helper; changed to as_chunks, final strict Clippy passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-015-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Earlier final-phase attempt, retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 101,
      "reason": "Clippy rejected a constant chunks_exact test helper; changed to as_chunks, final strict Clippy passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker exec orbitchat-015-local python scripts/audit-dependencies.py --output artifacts/inline-media-015/dependency-audit",
      "environment": "Earlier final-phase attempt, retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 1,
      "reason": "Environment preflight failed before auditors: git is absent inside the Arch image and ORBITCHAT_SOURCE_SHA was not supplied. Host supplies the known base SHA in the corrected invocation; audit lock hash remains authoritative."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python client/native/scripts/verify-ci-backend.py --profile debug --image orbitchat-015-fixture:local --output client/native/artifacts/inline-media-015/arch-integration",
      "environment": "Earlier final-phase attempt, retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 2,
      "reason": "Fixture setup/argument failure before client verification; corrected local environment and final integration passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\start-test-backend.py\" --output \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\inline-media-015\\windows-integration\" --rtc-bind-ip 192.168.1.9 --wait",
      "environment": "Earlier final-phase attempt, retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-inline-update-015-results.json",
      "process_exit_code": 1,
      "reason": "Fixture setup/argument failure before client verification; corrected local environment and final integration passed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN: physical devices/hardware GPU, signed release install/upgrade and original production problem reproduction",
      "environment": "Physical Windows desktop/production",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "This capture is controlled local candidate validation; no physical or production operation."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN: physical devices/hardware GPU, signed release install/upgrade and original production problem reproduction",
      "environment": "Physical Linux desktop/production",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "This capture is controlled local candidate validation; no physical or production operation."
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION; no dispatch/rerun/hosted build or testing.",
    "Tests ran on the complete candidate before code commit; source hashes bind it to the subsequent commit. No committed-SHA execution claim.",
    "Private signing/release package/install acceptance and feed publication are separate later steps, not claimed by this candidate report.",
    "Actual Slint updater controller/guards passed with a controlled runner; actual disabled-feed helper passed. Signed N/N+1 update/rollback acceptance is a later release step.",
    "Physical devices, host GUI, hardware GPU and original Windows crash/production calling reproduction NOT RUN.",
    "Default GPU features are compiled on Arch; both UI matrices render offscreen software.",
    "Existing platform signing/package/SFU tests retain their opt-in requirements; Arch integration separately runs its owned lifecycle/codec cases."
  ]
}
```
