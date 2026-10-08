# OrbitChat 0.1.9 release acceptance

PR #141 merged to integration. Exact application source: `118f25f3c18667cb96ab62e486414daf5cd2c69c`.
Windows and Arch packages were built locally from the clean merged source.
The existing private signing policy verified the application/helper and signed
metadata. Setup was built and its OS signature verified. Clean ZIP extraction,
inventory, PE dependencies, GUI subsystem and headless startup/media passed.
The actual signed Windows 0.1.8 → 0.1.9 update completed; forced startup failure
restored and started 0.1.8. Arch pacman install/start/media/software WGPU/uninstall
passed. A fresh static Linux verifier checked the candidate and rollback metadata.

The actual reported MP4 decoded PCM/video and passed UI controls using the exact
shipped media DLLs, without SDK fallback. An earlier local harness path-escaping
failure occurred before media tests and is retained. Whole-host module isolation
remains NOT VERIFIED because separately identified host extensions/shared CRTs
can be present. No physical peripherals or host settings were used or changed.

Signed 0.1.9 metadata and immutable ZIP/Arch/Setup files were published, downloaded
again through HTTPS, and verified by size, SHA256/SHA512, Ed25519 and Setup OS
authority. Rollback 0.1.8 metadata was renewed; older artifacts and metadata history
were retained. Pre/post snapshots prove unchanged backend/Caddy/service identities.
The merged backend changes were not deployed; this operation publishes client files.
Hosted CI was not used, restarted or awaited.

- [Windows Setup](https://ghostdrive.zapto.org/native/installers/0.1.9/OrbitChat-Setup-0.1.9-x86_64.exe)
- [Windows ZIP](https://ghostdrive.zapto.org/native/releases/0.1.9/OrbitChat-Rust-0.1.9-native-runtime-windows-x86_64.zip)
- [Arch package](https://ghostdrive.zapto.org/native/releases/0.1.9/orbitchat-rust-0.1.9-1-x86_64.pkg.tar.zst)

Local delivery: `I:\OrbitChat-Releases\0.1.9-118f25f`. Machine receipts and public readback are in
`native-file-and-linux-019-release-results.json` and delivery `Evidence/`.
Source-level results and physical desktop limits remain in
[the source report](native-file-and-linux-019.md).

## Test Evidence

Self-reported pointers below refer to retained local process exit records.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --workspace --release --locked",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe scripts/package.py windows --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\unsigned\"",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe scripts/verify-private-updater-guard.py I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat.exe --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\public-trust.json\"",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat.exe --build-info",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat.exe --verify-ui",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat.exe --verify-media",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --workspace --release --locked",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/sbin/python scripts/package.py arch --output /workspace/client/native/artifacts/release-0.1.9/arch",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/sbin/python scripts/verify-private-updater-guard.py /build/release/orbitchat --public-trust /workspace/client/native/artifacts/release-0.1.9/public-trust.json",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/release/orbitchat --build-info",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/release/orbitchat --verify-ui",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/release/orbitchat --verify-media",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe scripts/release-native.py --unsigned-windows \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\unsigned\\OrbitChat-Rust-0.1.9-native-runtime-windows-x86_64.zip\" --arch \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\arch\\orbitchat-rust-0.1.9-1-x86_64.pkg.tar.zst\" --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\public-trust.json\" --key-id orbitchat-private-20261006 --version 0.1.9 --minimum 0.1.0 --source-ref refs/heads/integration --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\signed\" --feed-dir \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\local-feed\" --private-key-provider C:\\Users\\scr\\AppData\\Local\\OrbitChat\\PrivateRelease\\20261006 --expected-current-sha256 c27b9d01d3a3826a613dab637242384ee02e10cb937c6ecd34ed786f4be9d50e",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/sign-process.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe scripts/build-windows-installer.py --package \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\signed\\OrbitChat-Rust-0.1.9-native-runtime-windows-x86_64.zip\" --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\public-trust.json\" --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\installer\" --authority-tool I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe --source-sha 118f25f3c18667cb96ab62e486414daf5cd2c69c",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/installer-process.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\actual-update-0.1.8-to-0.1.9.py\" --execute --authority-tool I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/updater-process.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:\\Temp\\orbitchat-019-clean-runtime-6xo0tt4d\\runtime\\orbitchat.exe --build-info",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:\\Temp\\orbitchat-019-clean-runtime-6xo0tt4d\\runtime\\orbitchat.exe --verify-ui",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:\\Temp\\orbitchat-019-clean-runtime-6xo0tt4d\\runtime\\orbitchat.exe --verify-media",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\scripts\\verify-private-updater-guard.py\" E:\\Temp\\orbitchat-019-clean-runtime-6xo0tt4d\\runtime\\orbitchat.exe --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\public-trust.json\"",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\scripts\\verify-windows-subsystem.py\" E:\\Temp\\orbitchat-019-clean-runtime-6xo0tt4d\\runtime\\orbitchat.exe E:\\Temp\\orbitchat-019-clean-runtime-6xo0tt4d\\runtime\\orbitchat-update.exe",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "pacman -U --noconfirm artifacts/release-0.1.9/arch/orbitchat-rust-0.1.9-1-x86_64.pkg.tar.zst",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --build-info",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --verify-ui",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --verify-media",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify-private-updater-guard.py /usr/bin/orbitchat-rust --public-trust artifacts/release-0.1.9/public-trust.json",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --gpu-probe /workspace/client/native/artifacts/release-0.1.9/arch-installed/gpu-software.png cpu",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "pacman -R --noconfirm orbitchat-rust",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/arch-installed/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --name orbitchat-019-verifier --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current,target=/source,readonly\" --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\static-verifier,target=/export\" --mount type=volume,source=orbitchat-rust-ci-feed-verifier-cargo-3b383aa0b9,target=/cargo --mount type=volume,source=orbitchat-rust-ci-feed-verifier-target-3b383aa0b9,target=/build -e ORBITCHAT_SOURCE_SHA=118f25f3c18667cb96ab62e486414daf5cd2c69c -e ORBITCHAT_UPDATE_TRUST_FILE=/source/client/native/artifacts/release-0.1.9/public-trust.json orbitchat-feed-verifier-1.98-musl:local cargo build -p orbitchat-release --release --locked",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/static-verifier/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --name orbitchat-019-verifier --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current,target=/source,readonly\" --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\static-verifier,target=/export\" --mount type=volume,source=orbitchat-rust-ci-feed-verifier-cargo-3b383aa0b9,target=/cargo --mount type=volume,source=orbitchat-rust-ci-feed-verifier-target-3b383aa0b9,target=/build -e ORBITCHAT_SOURCE_SHA=118f25f3c18667cb96ab62e486414daf5cd2c69c -e ORBITCHAT_UPDATE_TRUST_FILE=/source/client/native/artifacts/release-0.1.9/public-trust.json orbitchat-feed-verifier-1.98-musl:local cp /build/x86_64-unknown-linux-musl/release/orbitchat-release /export/orbitchat-release",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/static-verifier/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --name orbitchat-019-verifier --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current,target=/source,readonly\" --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\static-verifier,target=/export\" --mount type=volume,source=orbitchat-rust-ci-feed-verifier-cargo-3b383aa0b9,target=/cargo --mount type=volume,source=orbitchat-rust-ci-feed-verifier-target-3b383aa0b9,target=/build -e ORBITCHAT_SOURCE_SHA=118f25f3c18667cb96ab62e486414daf5cd2c69c -e ORBITCHAT_UPDATE_TRUST_FILE=/source/client/native/artifacts/release-0.1.9/public-trust.json orbitchat-feed-verifier-1.98-musl:local /export/orbitchat-release --build-info",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/static-verifier/manifest.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --network none --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9,target=/release,readonly\" --entrypoint /release/static-verifier/orbitchat-release orbitchat-feed-verifier-scratch:local --build-info",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/static-verifier/feed-validation.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --network none --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9,target=/release,readonly\" --entrypoint /release/static-verifier/orbitchat-release orbitchat-feed-verifier-scratch:local verify-manifest --config /release/public-trust.json --manifest /release/signed/native-update-manifest.json",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/static-verifier/feed-validation.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --network none --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9,target=/release,readonly\" --entrypoint /release/static-verifier/orbitchat-release orbitchat-feed-verifier-scratch:local verify-manifest --config /release/public-trust.json --manifest /release/signed/retained-rollback-manifest.json",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.9/static-verifier/feed-validation.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "\"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\packaged-real-media-a3\\owned-runtime-c69jg789\\harness\\orbitchat-0c3049d0392ccbd7.exe\" --exact media::pipeline::playback_tests::reported_mp4_decodes_pcm_frames_and_clock_with_one_play_pause --ignored --nocapture --test-threads=1",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/packaged-real-media.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "\"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\packaged-real-media-a3\\owned-runtime-c69jg789\\harness\\orbitchat-736d952a0b981fd2.exe\" --exact media_ui_tests::responsiveness::reported_mp4_runs_through_verified_http_slint_and_native_controls --ignored --nocapture --test-threads=1",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/packaged-real-media.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe \"I:\\orbi chat\\.tmp\\release-019-20261008\\verify-packaged-real-media.py\" --expected-archive-sha256 0b6b08bbdd0c103372f44ea01cc2a779cce8bb68621653d50230efc0344fa98e --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.9\\packaged-real-media-a2\"",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Evidence/packaged-media-harness-initial-failure.json",
      "reason": "Harness evidence-path escaping failed before either media test ran. Original attempt retained; corrected path and new a3 attempt passed without changing application/package or weakening module checks.",
      "process_exit_code": 1
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe verify-manifest --config I:\\OrbitChat-Releases\\0.1.9-118f25f\\Trust\\public-trust.json --manifest I:\\OrbitChat-Releases\\0.1.9-118f25f\\public-downloads\\native-update-manifest.json",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "public-verification.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe verify-windows-file --config I:\\OrbitChat-Releases\\0.1.9-118f25f\\Trust\\public-trust.json --file I:\\OrbitChat-Releases\\0.1.9-118f25f\\public-downloads\\OrbitChat-Setup-0.1.9-x86_64.exe",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "public-verification.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.tmp\\release-019-20261008\\public-verify.py\"",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "public-verification.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "SSH reviewed server-after.py; sudo -S -p empty python3 -; script SHA and exact safe output recorded",
      "environment": "Read-only server snapshot after file publication; no service changes or remote builds/tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/server-after-result.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 physical GPU/audio, actual Niri/file-manager desktop",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only headless media and software WGPU were exercised; no host peripheral/display/keyring access."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 physical GPU/audio, actual Niri/file-manager desktop",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only headless media and software WGPU were exercised; no host peripheral/display/keyring access."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 interactive Setup installation into the real user profile",
      "environment": "Local Windows or owned Arch container; no hosted build/test runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Setup build and OS signature verified; actual signed ZIP update/start/rollback ran in isolated portable fixtures. Real installation untouched."
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION. No workflow dispatch, reruns or result polling; automatic runs may exist.",
    "Publication is client files and signed metadata only. Merged backend upload-policy/security changes are NOT deployed to production by this release.",
    "Source tests, two-account integrations, isolated Wayland/Secret Service and advisory audits are recorded in native-file-and-linux-019.md; those are not physical Niri acceptance.",
    "Whole-host module isolation is NOT VERIFIED. Exact previously observed host extension paths and shared System32 CRTs are recorded separately; unknown external media libraries still fail the gate.",
    "Real MP4 debug harnesses test release-shipped media DLLs, not physical audio/GPU or every release UI execution path.",
    "Private-self-signed CNG/Ed25519 policy is unchanged; no public-CA/TSA claim and no private keys in delivery.",
    "Arch package install/start/software WGPU/uninstall passed. Full signed Arch N-to-N+1/polkit rollback was not rerun for this release.",
    "Historical artifacts, rollback metadata history, backend, database, Caddy, firewall and router configuration were preserved."
  ]
}
```
