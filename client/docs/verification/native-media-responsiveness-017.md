# Media controls, conversation scrolling and first frames0.1.7

LOCAL_VALIDATION: PASS. Windows/Arch11/11 commands each: strict fmt/check/Clippy, workspace tests, actual headless UI/media/updater and three renders. Library86 passed/2 ignored; main38 passed/1 ignored, including20 existing body-loader regressions. Both real two-account API/realtime/private file integrations, actual LiveKit PCM/video and unfiltered dependency audit passed.

First click previously focused a FocusScope above TouchArea instead of activating. The focus now comes from the accepting pointer handler; real first press/release, keyboard and rapid intent transitions passed. Transport ACKs are immediate and revision/player/epoch-fenced; polling cannot overwrite a newer intent. Replacement and EOS revoke old intent. No interaction test relies only on calling the native callback: the pointer test uses actual Slint events; native clock tests exercise actual GStreamer.

The conversation tracked only ScrollView.scrolled, but the locked style scrollbar wheel mutates its value without that callback. Tracking actual content-y fixes wheel over scrollbar, content wheel and reading history across model growth; tested in actual OrbitChat list. Scope changes explicitly return to tail. The compiler rejected a generic ListView wrapper, so the final correction remains in the actual list.

AppSink now delivers decoded paused preroll as well as playing samples. Posters receive preroll with fake audio without starting clocks. Verified staging and decoder construction run on a blocking worker, with cancellation/epoch fences before/after and no extra whole-body copy. Complete authorized size/SHA verification still precedes decoding. A real paused H264 regression verified pixels before Play, then one Play advancing timestamps/clock and one Pause stopping them.

## Controlled4MiB observations

| Platform | Cold first rendered frame | Warm | Shared preview/Play |
|---|---:|---:|---:|
| Windows | 1611.7 ms | 246.5 ms | 1328.5 ms |
| Linux | 1053.3 ms | 234.4 ms | 820.7 ms |

MP4 contains real320x180 H264 pixels plus a valid free box to total4MiB; metadata is paced25ms and content8ms/64KiB locally. Cold runs in a fresh child process, rather than reusing initialized GStreamer state. Body verification, staging, decoder open, first native frame and Slint update timestamps are retained in the index. Warm reuse performed fresh metadata authorization without another content GET; concurrent poster/Play used one shared content GET. Replacement, rapid native controls, EOS replay and tampered-byte rejection passed. These are single controlled observations, not a production or0.1.6 speedup guarantee.

Actual integration receiver counts: {"Windows": {"pcm_samples": 213600, "video_frames": 49, "distinct_hashes": 49}, "Linux": {"pcm_samples": 152160, "video_frames": 37, "distinct_hashes": 37}}.

Earlier final-stage compiler/lint/test-helper failures are retained, with final corrected commands exiting0. No tests were removed or weakened.

![Windows media cards](../images/media-responsiveness-017/windows-a4-chat-media-posters.png)

![Arch loading](../images/media-responsiveness-017/arch-a4-chat-media-loading.png)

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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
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
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-responsiveness-017\\windows-a4-chat-media-posters.png','1280','900','chat-media-posters')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-responsiveness-017\\windows-a4-chat-attachments.png','1280','900','chat-attachments')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-responsiveness-017\\windows-a4-chat-media-loading.png','1280','900','chat-media-loading')\"",
      "environment": "Local Windows MSVC/GStreamer desktop/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Earlier final-stage attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 1,
      "reason": "Slint ListView rejected a generic children wrapper; correction moved into actual conversation list and test now uses actual OrbitChat UI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Earlier final-stage attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 1,
      "reason": "Slint subtraction needed whitespace to distinguish hyphenated property names; corrected."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Earlier final-stage attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 1,
      "reason": "Strict Clippy rejected adjacent if formatting and test cleanup used nonexistent close instead of shutdown; corrected."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo fmt --all -- --check",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo check --workspace --locked",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo test --workspace --locked -- --test-threads=1",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo build --workspace --locked",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-017-local /build/debug/orbitchat --verify-ui",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local /build/debug/orbitchat --verify-media",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local /build/debug/orbitchat --verify-updater",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-017-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-responsiveness-017/arch-a4-chat-media-posters.png 1280 900 chat-media-posters",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-017-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-responsiveness-017/arch-a4-chat-attachments.png 1280 900 chat-attachments",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-017-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/media-responsiveness-017/arch-a4-chat-media-loading.png 1280 900 chat-media-loading",
      "environment": "Owned Arch Docker default GPU/media; software headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo check --workspace --locked",
      "environment": "Earlier final-stage attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 101,
      "reason": "Slint ListView rejected a generic children wrapper; correction moved into actual conversation list and test now uses actual OrbitChat UI."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo check --workspace --locked",
      "environment": "Earlier final-stage attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 101,
      "reason": "Slint subtraction needed whitespace to distinguish hyphenated property names; corrected."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-017-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Earlier final-stage attempt retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 101,
      "reason": "Strict Clippy rejected adjacent if formatting and test cleanup used nonexistent close instead of shutdown; corrected."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/verify-ci-backend.py --profile debug --image orbitchat-017-fixture:local",
      "environment": "Owned local Compose; synthetic two accounts, HTTP/WebSocket/private files and real LiveKit PCM/video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\start-test-backend.py\" --output \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-responsiveness-017\\windows-integration-a1\" --rtc-bind-ip 192.168.1.9 --wait",
      "environment": "Owned local Compose; synthetic two accounts, HTTP/WebSocket/private files and real LiveKit PCM/video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-api','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-responsiveness-017\\windows-integration-a1\\owner.json')\"",
      "environment": "Owned local Compose; synthetic two accounts, HTTP/WebSocket/private files and real LiveKit PCM/video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-live-ui','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\media-responsiveness-017\\windows-integration-a1\\owner.json')\"",
      "environment": "Owned local Compose; synthetic two accounts, HTTP/WebSocket/private files and real LiveKit PCM/video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "cargo-audit audit --file /workspace/client/native/Cargo.lock --db /cargo/advisory-db/repository --deny unsound --json",
      "environment": "Owned local Arch; unfiltered auditors",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "npm audit --prefix /workspace/client --package-lock-only --include=dev --audit-level=high --json",
      "environment": "Owned local Arch; unfiltered auditors",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "npm audit --prefix /workspace/client/scripts/contract-generator --package-lock-only --include=dev --audit-level=high --json",
      "environment": "Owned local Arch; unfiltered auditors",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-media-responsiveness-017-results.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN: physical devices/hardware GPU, original production crash/call failures and production video latency",
      "environment": "Physical desktop/production",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless synthetic local fixtures only; production services and host devices untouched."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN: physical devices/hardware GPU, original production crash/call failures and production video latency",
      "environment": "Physical desktop/production",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless synthetic local fixtures only; production services and host devices untouched."
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION; no dispatch/rerun or hosted builds.",
    "A fresh child process measures a real320x180 H264 MP4 padded by a valid free box to4MiB, with25ms metadata and8ms/64KiB controlled local pacing and fake audio. This measures full transfer/verification/staging/decoder/Slint; it does not establish production-network or high-resolution/hardware latency, nor a quantitative comparison with0.1.6.",
    "Tests ran on the complete candidate before commit; LF-normalized source hashes bind it to Git objects. No executed-yet-uncreated commit-SHA claim.",
    "Physical devices, visible host GUI, hardware GPU and original production failures NOT RUN.",
    "Signed release/Setup/install/actual N/N+1 update and feed publication are subsequent separate phases, not claimed by this candidate capture."
  ]
}
```
