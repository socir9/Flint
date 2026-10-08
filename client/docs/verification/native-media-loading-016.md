# Inline media presentation and prioritized loading 0.1.6

Local Windows/Arch matrix PASS:12/12 full commands each, strict fmt/check/Clippy, workspace tests, headless UI/media/updater, three actual renders per platform,20 loader regressions. Library85 passed/2 ignored; binary35 passed/1 ignored. After screenshot inspection a presentation-only correction placed the video title at the top, centered icons and removed overlapping empty-preview text. The final UI then passed11/11 targeted commands on each platform, including strict compile/Clippy, real player slider/lifecycle tests and new snapshots; unrelated library tests were not rerun. Existing platform opt-in tests remain opt-in. Both two-account HTTP/WebSocket/private upload integrations and actual LiveKit PCM/video receiver assertions passed, as did unfiltered audits.

Video cards use natural poster proportions, central Play and overlaid transport controls. Audio cards use compact controls with nonoverlapping loading/error text. Actual Slint pointer seek/volume gestures and model updates were exercised. No visible GUI/physical devices were used.

Clicked files get foreground priority. Poster and Play share in-flight or retained immutable bodies, with fresh metadata authorization on retained reuse and exact size/SHA256 verification. View/account changes cancel results; one canceled consumer does not cancel another. Permission errors are terminal; scheduling preemption requeues posters. Source review closed live allocation accounting and hidden async-writer full-buffer copying issues before validation.

Controlled speed observations: {"windows": ["MEDIA_LOADING retained_body_reauthorization_ms=0.50 content_gets=1", "MEDIA_LOADING foreground_completion_ms=1.42 blocked_preview_transfers=2 content_gets=1"], "arch": ["MEDIA_LOADING retained_body_reauthorization_ms=0.90 content_gets=1", "MEDIA_LOADING foreground_completion_ms=1.15 blocked_preview_transfers=2 content_gets=1"]}. Foreground completed while both unrelated background transfers remained gated; poster plus first Play used one content GET. These are local fixtures, not a production latency guarantee.

Actual media receiver counts: {"Windows": {"pcm_samples": 212640, "video_frames": 66, "distinct_hashes": 64}, "Linux": {"pcm_samples": 151680, "video_frames": 24, "distinct_hashes": 24}}.

Earlier final-phase Clippy failures are retained in the result index; named preview-request type fixed them. No tests or security checks were removed. Signed release/install/update acceptance and live publication are not claimed by this candidate report.

![Windows compact cards](../images/media-loading-016/windows-a3-chat-media-posters.png)

![Arch loading state](../images/media-loading-016/arch-a3-chat-media-loading.png)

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
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--workspace','--locked','--no-default-features','--features','desktop,media','--','--test-threads=1')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('build','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-ui')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-media')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-updater')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-a2-chat-media-posters.png','1280','900','chat-media-posters')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-a2-chat-attachments.png','1280','900','chat-attachments')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-a2-chat-media-loading.png','1280','900','chat-media-loading')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--locked','--no-default-features','--features','desktop,media','--bin','orbitchat','media_assets::tests','--','--test-threads=1','--nocapture')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo fmt --all -- --check",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo check --workspace --locked",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo test --workspace --locked -- --test-threads=1",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo build --workspace --locked",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --verify-ui",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --verify-media",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --verify-updater",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-loading-016/arch-a2-chat-media-posters.png 1280 900 chat-media-posters",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-loading-016/arch-a2-chat-attachments.png 1280 900 chat-attachments",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-loading-016/arch-a2-chat-media-loading.png 1280 900 chat-media-loading",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo test --locked --bin orbitchat media_assets::tests -- --test-threads=1 --nocapture",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('fmt','--all','--','--check')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--locked','--no-default-features','--features','desktop,media','--bin','orbitchat','media_ui_tests','--','--test-threads=1')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('build','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-ui')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-media')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-updater')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-a3-chat-media-posters.png','1280','900','chat-media-posters')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-a3-chat-attachments.png','1280','900','chat-attachments')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-a3-chat-media-loading.png','1280','900','chat-media-loading')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo fmt --all -- --check",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo check --workspace --locked",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo test --locked --bin orbitchat media_ui_tests -- --test-threads=1",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo build --workspace --locked",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --verify-ui",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --verify-media",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --verify-updater",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-loading-016/arch-a3-chat-media-posters.png 1280 900 chat-media-posters",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-loading-016/arch-a3-chat-attachments.png 1280 900 chat-attachments",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-016-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-loading-016/arch-a3-chat-media-loading.png 1280 900 chat-media-loading",
      "environment": "Owned local Arch Docker default GPU/media; software offscreen UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/verify-ci-backend.py --profile debug --image orbitchat-016-fixture:local",
      "environment": "Local owned Compose; synthetic two accounts, private uploads, actual PCM/video; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\start-test-backend.py\" --output \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-integration-a1\" --rtc-bind-ip 192.168.1.9 --wait",
      "environment": "Local owned Compose; synthetic two accounts, private uploads, actual PCM/video; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-api','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-integration-a1\\owner.json')\"",
      "environment": "Local owned Compose; synthetic two accounts, private uploads, actual PCM/video; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-live-ui','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-loading-016\\windows-integration-a1\\owner.json')\"",
      "environment": "Local owned Compose; synthetic two accounts, private uploads, actual PCM/video; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "cargo-audit audit --file /workspace/client/native/Cargo.lock --db /cargo/advisory-db/repository --deny unsound --json",
      "environment": "Owned local Arch; unfiltered dependency audits",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "npm audit --prefix /workspace/client --package-lock-only --include=dev --audit-level=high --json",
      "environment": "Owned local Arch; unfiltered dependency audits",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "npm audit --prefix /workspace/client/scripts/contract-generator --package-lock-only --include=dev --audit-level=high --json",
      "environment": "Owned local Arch; unfiltered dependency audits",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Earlier final-phase attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 1,
      "reason": "Clippy type-complexity in nested preview queue; named request type added, final strict Clippy passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-016-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Earlier final-phase attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-loading-016-results.json",
      "process_exit_code": 101,
      "reason": "Clippy type-complexity in nested preview queue; named request type added, final strict Clippy passed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN: physical microphone/camera/audio, hardware GPU, original production failure reproduction",
      "environment": "Physical desktop/production",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless synthetic local validation only; no device or production-service changes."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN: physical microphone/camera/audio, hardware GPU, original production failure reproduction",
      "environment": "Physical desktop/production",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless synthetic local validation only; no device or production-service changes."
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION; no hosted builds, dispatch or rerun.",
    "Complete candidate was tested before commit. LF-normalized input hashes bind it to committed code, rather than asserting execution on an uncreated SHA.",
    "Controlled foreground/cache timing measures local fixtures, not production-network playback latency. Playback still needs the full authorized body; no Range/streaming backend change.",
    "Bodies: up to100MiB/file,128MiB total including live consumer and retired-transfer allocations,8 entries,60s TTL; two background transfer slots plus one foreground. Decoded image/frame allocations have separate existing limits.",
    "Physical devices, visible GUI, hardware GPU, Windows Setup installation and original production crash/call failure reproduction NOT RUN.",
    "Signed release packaging, real N/N+1 portable update/rollback and publication are separate subsequent acceptance phases."
  ]
}
```
