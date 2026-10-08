# Native 0.1.9 combined file, desktop and conversation follow-up

LOCAL_VALIDATION: PASS for the executed local source matrix. HOSTED_CI: NOT USED FOR VALIDATION.
This is source acceptance, not a claim that 0.1.9 was installed or published.

Both Windows and Arch passed fmt/check/strict Clippy/workspace tests, actual reported MP4
decoding/control tests, build, headless UI/media/updater probes and four 1280x900 renders.
Six additional 800x600 renders were inspected: friend modal, multiline composer and compact call.
Two-account HTTP/WebSocket/private attachment/voice/video integrations passed on both platforms,
including actual decoded PCM and changing video frames over the owned LiveKit service.
Arch additionally exercised native Wayland offers with SCM_RIGHTS and a real isolated
Secret Service write/read/delete lifecycle. Dependency advisory gates passed without ignored advisories.

## Findings and changes

- Playback/session controls previously waited behind long uploads. Upload, verified file download
  and preview preparation now run independently; priority Leave cancels connection attempts and
  stops local media before the server's REST acknowledgement. Late successful RTC connections
  are closed. Multiple dropped files use a bounded FIFO that pauses on failure and clears on cancellation; stale queued drops cannot restart after cancellation. Navigation preserves completed attachments in their original account/scope draft.
- Rebuilding the Slint message model and changing video geometry could reset reading position.
  Stable row identity and fixed video-card geometry preserve selection and upward scrolling.
  Pointer/scroll tests exercise repeated video updates and a newly arriving message.
- Wayland's locked backend did not deliver native file drops. A narrow guest queue on the
  existing connection handles local URI-list offers without reading clipboard data or replacing
  winit's socket reader. Real Niri desktop acceptance is still NOT RUN.
- Protected session storage failures now have safe typed causes and retry in Account settings.
  An isolated keyring roundtrip passed; the operator's actual keyring configuration is unknown.
- Chat text is selectable/read-only. Friend search follows the supplied references, ignores stale
  replies and preserves current input. The composer supports bounded multiline editing,
  Shift+Enter newline and one Enter send. Call context stays compact above the profile outside
  its conversation; errors use a bottom/contextual presentation instead of the old top banner.
- Client/server default byte ceilings are removed. Streaming spool/hash/scan and disk-backed
  verified downloads retain integrity and bounded memory. Positive operator policies remain.
  Unscanned files are visibly labelled; scanner failures are not treated as size exceptions.
  Originals are preserved; recorded voice uses Ogg/Opus and previews are local derivatives.
- The backend now serves exactly the inspected snapshot from an immutable verified key, preventing
  presigned-source replay from changing ready content. Database sessions end before slow I/O.
  Avatar scanner refusal precedes decoding, and hostile decoder reads are separately bounded.

See [operations and log locations](native-file-and-linux-019-operations.md),
[Linux service details](linux-desktop-services.md), and
[backend evidence](../../../server/docs/verification/native-file-transfer-019.md).

## Evidence identity and limits

Tested base: `88f7fe38efc50e93e7a69ee8a2b414ac9989accd` plus the exact working-source manifest `90b393e0cb47082e7e8d511f1f9279b8098522dd64bc6de8776a553786ad2417`.
The [sanitized process index](native-file-and-linux-019-results.json) retains exact argv, actual exit codes, logs and source hashes.
Workspace totals (across test binaries): {"windows": {"passed": 260, "failed": 0, "ignored": 8}, "linux": {"passed": 245, "failed": 0, "ignored": 8}}.

Earlier compiler/lint/protocol-fixture failures are retained. Initial integration startup exhausted Docker automatic IPAM before tests; the retry changed only its owned fixture subnet. No existing networks/containers/volumes were pruned. Auditor setup failures (missing host cargo-audit/container git) are retained separately from the successful unfiltered audit.

- HOSTED_CI: NOT USED FOR VALIDATION.
- No live backend, scanner configuration or update feed was changed by these validations.
- Actual Niri/file-manager/Intel Arc B580 and physical Windows audio/GPU/credential-store acceptance NOT RUN; isolated Wayland protocol and Secret Service tests are separate evidence.
- Portal-only file-drop MIME is unsupported; text/uri-list and Attach file are supported.
- No Windows/Arch release package/install/update lifecycle for 0.1.9 is claimed here.
- Workspace ignored checks are enumerated in the JSON. Actual MP4 runs on both platforms; isolated keyring and three owned-LiveKit lifecycle tests run separately on Linux. Three private signing-store release checks on Windows were NOT RUN; owned LiveKit lifecycle filters were explicitly run on both platforms. Linux privileged restart and actual pacman install/start/rollback/uninstall checks were NOT RUN; no release acceptance is claimed.
- Unbounded means no default application byte ceiling; positive operator policies, provider capabilities, scan/decoder budgets, disk capacity and metadata integer representation remain.
- Large-file scanner exception needs explicit deployment policy; scanner outages fail closed. Avatars remain scan-required.
- RustSec/npm audits cover the locked dependency sets, not every bundled C/C++ library or OS component.
- Exact working source is bound by LF-normalized hashes, not falsely identified as the unmodified base SHA.

## Final backend dependency audit

A local audit after the first push found 23 advisories in five Python packages.
The bounded security refresh keeps the existing major compatibility ranges and
updates the affected locked packages. Final unfiltered strict pip-audit: **0 known
advisories**, 102 frozen requirements, no ignored advisories or skipped packages.
The original failing audit and cache/setup failures remain in backend evidence.
The backend suite/runtime were rerun on the final lock; fresh Windows and Arch
two-account/native-media integrations also passed. Native source bytes did not
change during this dependency refresh; source matrices above remain applicable.
This does not close or classify every alert on GitHub's separate default branch.

Audited versions: `httpcore2 2.12.0`, `httpx2 2.12.0`, `multidict 6.9.1`, `pyjwt 2.15.1`, `urllib3 2.8.0`.

Final normalized `server/uv.lock` SHA256: `2b93f3be298bf95b1838f1bb5c9ef88ab7d74f76328ad67530cc18362f398808`. Primary release/advisory references and full backend evidence are in the linked backend report. No production service or feed was changed.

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
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\00.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\01.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\02.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--workspace','--locked','--no-default-features','--features','desktop,media','--','--test-threads=1')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\03.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--workspace','--locked','--no-default-features','--features','desktop,media','reported_mp4','--','--ignored','--nocapture','--test-threads=1')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\04.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('build','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\05.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-ui')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\06.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-media')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\07.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--verify-updater')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\08.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\friends-search.png','1280','900','friends-search')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\09.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\friends-search-results.png','1280','900','friends-search-results')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\10.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\chat-composer.png','1280','900','chat-composer')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\11.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\friends-call-compact.png','1280','900','friends-call-compact')\"",
      "environment": "Local Windows, Rust desktop/media, synthetic headless peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a7\\12.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo fmt --all -- --check",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\00.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo check --workspace --locked",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\01.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\02.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo test --workspace --locked -- --test-threads=1",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\03.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo test --workspace --locked reported_mp4 -- --ignored --nocapture --test-threads=1",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\04.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo build --workspace --locked",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\05.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --verify-ui",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\06.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --verify-media",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\07.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --verify-updater",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\08.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/linux-a7/friends-search.png 1280 900 friends-search",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\09.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/linux-a7/friends-search-results.png 1280 900 friends-search-results",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\10.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/linux-a7/chat-composer.png 1280 900 chat-composer",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\11.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/linux-a7/friends-call-compact.png 1280 900 friends-call-compact",
      "environment": "Owned Arch Docker, Rust default GPU/media, no host peripherals",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a7\\12.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-019-local cargo test --locked --bin orbitchat ptt_ui::wayland_drop::tests -- --nocapture",
      "environment": "Isolated Arch protocol/Secret Service fixture; no host bus/display/keyring",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\platform-a2\\00.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-019-local cargo test --locked --lib network::vault::tests -- --nocapture",
      "environment": "Isolated Arch protocol/Secret Service fixture; no host bus/display/keyring",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\platform-a2\\01.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-019-local python3 /workspace/client/native/artifacts/file-linux-019/isolated-keyring.py",
      "environment": "Isolated Arch protocol/Secret Service fixture; no host bus/display/keyring",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\platform-keyring-a1\\00.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\file-transfer-audit-019\\windows-owned-media.py\"",
      "environment": "Owned local Compose, two synthetic accounts, PostgreSQL/Redis/MinIO/LiveKit; real decoded PCM/video; no hardware",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-integration-a3.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\file-transfer-audit-019\\arch-integration-subnet.py\" --profile debug --image orbitchat-019-acceptance:local",
      "environment": "Owned local Compose, two synthetic accounts, PostgreSQL/Redis/MinIO/LiveKit; real decoded PCM/video; no hardware",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\arch-integration-a3.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('fmt','--all','--','--check')\"",
      "environment": "Actual headless UI callbacks and held synthetic file HTTP transfers; no hardware",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\review-fix-a1\\windows\\00.log",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('test','--locked','--bin','orbitchat','--no-default-features','--features','desktop,media','media_session_tests::review_','--','--nocapture','--test-threads=1')\"",
      "environment": "Actual headless UI callbacks and held synthetic file HTTP transfers; no hardware",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\review-fix-a1\\windows\\01.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-019-local cargo fmt --all -- --check",
      "environment": "Actual headless UI callbacks and held synthetic file HTTP transfers; no hardware",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\review-fix-a1\\linux\\00.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-019-local cargo test --locked --bin orbitchat media_session_tests::review_ -- --nocapture --test-threads=1",
      "environment": "Actual headless UI callbacks and held synthetic file HTTP transfers; no hardware",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\review-fix-a1\\linux\\01.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker exec -e ORBITCHAT_SOURCE_SHA=88f7fe38efc50e93e7a69ee8a2b414ac9989accd orbitchat-019-local python scripts/audit-dependencies.py --output artifacts/file-linux-019/dependency-audit-a3",
      "environment": "Local Arch container; unfiltered RustSec and retained npm tool locks; head is base, exact locks bound below",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\dependency-audit-a3\\manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\windows-friends-search-results.png','800','600','friends-search-results')\"",
      "environment": "Actual Slint software render, 800x600, synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\windows-friends-search-results.png",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\windows-chat-composer.png','800','600','chat-composer')\"",
      "environment": "Actual Slint software render, 800x600, synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\windows-chat-composer.png",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CommandArguments @('I:\\OrbitChat-BuildCache\\windows-native\\debug\\orbitchat.exe','--snapshot','I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\windows-friends-call-compact.png','800','600','friends-call-compact')\"",
      "environment": "Actual Slint software render, 800x600, synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\windows-friends-call-compact.png",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/small-captures/linux-friends-search-results.png 800 600 friends-search-results",
      "environment": "Actual Slint software render, 800x600, synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\linux-friends-search-results.png",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/small-captures/linux-chat-composer.png 800 600 chat-composer",
      "environment": "Actual Slint software render, 800x600, synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\linux-chat-composer.png",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-019-local /build/debug/orbitchat --snapshot /workspace/client/native/artifacts/file-linux-019/small-captures/linux-friends-call-compact.png 800 600 friends-call-compact",
      "environment": "Actual Slint software render, 800x600, synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\small-captures\\linux-friends-call-compact.png",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo check --workspace --locked",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a1\\01.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 101
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo check --workspace --locked",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a2\\01.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 101
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo check --workspace --locked",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a3\\01.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 101
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a4\\02.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 101
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_REAL_MEDIA_FILE=/fixtures/reported.mp4 orbitchat-019-local cargo clippy --workspace --all-targets --locked -- -D warnings",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\linux-a5\\02.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 101
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-019-local cargo test --locked --bin orbitchat ptt_ui::wayland_drop::tests -- --nocapture",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\platform-a1\\02.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 101
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a1\\01.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 1
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a2\\01.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 1
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('check','--workspace','--locked','--no-default-features','--features','desktop,media')\"",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a3\\01.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 1
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -Command \"& 'I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\native-cargo.ps1' -CargoArguments @('clippy','--workspace','--all-targets','--locked','--no-default-features','--features','desktop,media','--','-D','warnings')\"",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-a4\\02.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 1
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\scripts\\start-test-backend.py\" --output \"I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-integration-a1\" --rtc-bind-ip 192.168.1.9 --wait",
      "environment": "Earlier final-stage local attempt; retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-integration-a1\\setup.log",
      "reason": "Compiler/lint or protocol-fixture failure; corrected before final matrix",
      "process_exit_code": 1
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python \"I:\\orbi chat\\.tmp\\file-transfer-audit-019\\windows-integration.py\"",
      "environment": "Initial owned local Compose startup",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-integration-a1.log",
      "reason": "Docker default subnet pools exhausted before application tests; retry used isolated explicit IPAM 10.253.119.0/24 without deleting existing resources"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python client/native/scripts/audit-dependencies.py --output client/native/artifacts/file-linux-019/dependency-audit-a1",
      "environment": "Initial local auditor setup attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local tool process output, 2026-10-08; exit 1",
      "reason": "Host cargo-audit unavailable; no auditor ran"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker exec orbitchat-019-local python scripts/audit-dependencies.py --output artifacts/file-linux-019/dependency-audit-a2",
      "environment": "Initial local auditor setup attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local tool process output, 2026-10-08; exit 1",
      "reason": "Container git unavailable; corrected by passing base source identity explicitly; actual lock hashes recorded"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN \u2014 actual desktop/hardware reproduction and native 0.1.9 package lifecycle",
      "environment": "Operator desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Task validation was local/headless; no physical peripherals or host desktop accessed"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "NOT RUN \u2014 actual desktop/hardware reproduction and native 0.1.9 package lifecycle",
      "environment": "Operator desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Task validation was local/headless; no physical peripherals or host desktop accessed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\file-transfer-audit-019\\windows-security-a1.py\"",
      "environment": "Fresh owned Compose built from final Python security lock; two accounts, private audio/video and real LiveKit receiver",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\windows-security-a1.log",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python \"I:\\orbi chat\\.tmp\\file-transfer-audit-019\\arch-security-a1.py\" --profile debug --image orbitchat-019-acceptance:local",
      "environment": "Fresh owned Compose built from final Python security lock; two accounts, private audio/video and real LiveKit receiver",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.worktrees\\microphone-audio-settings\\client\\native\\artifacts\\file-linux-019\\arch-security-a1.log",
      "process_exit_code": 0
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION.",
    "No live backend, scanner configuration or update feed was changed by these validations.",
    "Actual Niri/file-manager/Intel Arc B580 and physical Windows audio/GPU/credential-store acceptance NOT RUN; isolated Wayland protocol and Secret Service tests are separate evidence.",
    "Portal-only file-drop MIME is unsupported; text/uri-list and Attach file are supported.",
    "No Windows/Arch release package/install/update lifecycle for 0.1.9 is claimed here.",
    "Workspace ignored checks are enumerated in the JSON. Actual MP4 runs on both platforms; isolated keyring and three owned-LiveKit lifecycle tests run separately on Linux. Three private signing-store release checks on Windows were NOT RUN; owned LiveKit lifecycle filters were explicitly run on both platforms. Linux privileged restart and actual pacman install/start/rollback/uninstall checks were NOT RUN; no release acceptance is claimed.",
    "Unbounded means no default application byte ceiling; positive operator policies, provider capabilities, scan/decoder budgets, disk capacity and metadata integer representation remain.",
    "Large-file scanner exception needs explicit deployment policy; scanner outages fail closed. Avatars remain scan-required.",
    "RustSec/npm audits cover the locked dependency sets, not every bundled C/C++ library or OS component.",
    "Exact working source is bound by LF-normalized hashes, not falsely identified as the unmodified base SHA."
  ]
}
```
