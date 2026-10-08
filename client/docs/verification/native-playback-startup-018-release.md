# OrbitChat 0.1.8 release acceptance

PR #139 merged; exact application source `b7cb377572e93e76ecf3ac76d26568e73aedfdcf`.
Both release packages were built locally. Windows signed ZIP, Setup OS signature,
clean extraction/PE dependencies/headless startup and actual signed0.1.7→0.1.8
update passed. Forced restart failure restored0.1.7. Arch pacman install/start,
media, software WGPU and uninstall passed. The newly rebuilt static verifier
validated candidate and rollback signatures locally and during publication.

The actual reported MP4 also passed native PCM/video/clock and HTTP-to-Slint
controls using verified packaged GStreamer/FFmpeg DLLs, with SDK paths removed.
The strict whole-host isolation attempt remains FAIL: injected Windhawk and
registered OS extensions were present. The separate media-runtime gate passed;
unknown external media libraries still fail. Whole-host isolation and physical
output remain NOT VERIFIED. This does not establish the cause of the original
physical-device freeze. No Windhawk or OS settings were changed.

Publication and HTTPS readback verified signed metadata, artifact size/SHA256/
SHA512, Setup Authenticode and retained rollback. Pre/post snapshots confirm
unchanged backend, Caddy and service identities and preservation of prior files.
The real Windows installation was not modified by acceptance fixtures. Automatic
GitHub checks were observed once only; they were not used for validation.

No quantitative update speedup is claimed:0.1.8 removes repeated historical
archive work while keeping independent integrity checks. The previous benchmark
used different pacing and is not a controlled OS comparison.

Files:

- [Windows Setup](https://ghostdrive.zapto.org/native/installers/0.1.8/OrbitChat-Setup-0.1.8-x86_64.exe)
- [Arch package](https://ghostdrive.zapto.org/native/releases/0.1.8/orbitchat-rust-0.1.8-1-x86_64.pkg.tar.zst)

## Test Evidence

SELF-REPORTED evidence references retained local process receipts; no hosted identity is asserted.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --workspace --release --locked",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe scripts/package.py windows --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\unsigned\"",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe scripts/verify-private-updater-guard.py I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat.exe --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\public-trust.json\"",
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/sbin/python scripts/package.py arch --output /workspace/client/native/artifacts/release-0.1.8/arch",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/sbin/python scripts/verify-private-updater-guard.py /build/release/orbitchat --public-trust /workspace/client/native/artifacts/release-0.1.8/public-trust.json",
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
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
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-private-build.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe scripts/release-native.py --unsigned-windows \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\unsigned\\OrbitChat-Rust-0.1.8-native-runtime-windows-x86_64.zip\" --arch \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\arch\\orbitchat-rust-0.1.8-1-x86_64.pkg.tar.zst\" --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\public-trust.json\" --key-id orbitchat-private-20261006 --version 0.1.8 --minimum 0.1.0 --source-ref refs/heads/integration --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\signed\" --feed-dir \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\local-feed\" --private-key-provider C:\\Users\\scr\\AppData\\Local\\OrbitChat\\PrivateRelease\\20261006 --expected-current-sha256 43a6742a81d0bdcfe8df242fee1eecf7f12307d625ae7707c976f639a77b3d4f",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/sign-process.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe scripts/build-windows-installer.py --package \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\signed\\OrbitChat-Rust-0.1.8-native-runtime-windows-x86_64.zip\" --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\public-trust.json\" --output \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\installer\" --authority-tool I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe --source-sha b7cb377572e93e76ecf3ac76d26568e73aedfdcf",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/installer-process.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\actual-update-0.1.7-to-0.1.8.py\" --execute --authority-tool I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/updater-process.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:\\Temp\\orbitchat-018-clean-runtime-2jxu13i7\\runtime\\orbitchat.exe --build-info",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:\\Temp\\orbitchat-018-clean-runtime-2jxu13i7\\runtime\\orbitchat.exe --verify-ui",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "E:\\Temp\\orbitchat-018-clean-runtime-2jxu13i7\\runtime\\orbitchat.exe --verify-media",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\scripts\\verify-private-updater-guard.py\" E:\\Temp\\orbitchat-018-clean-runtime-2jxu13i7\\runtime\\orbitchat.exe --public-trust \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\public-trust.json\"",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:\\OrbitChat-Releases\\0.1.2-live-20261007\\transport-venv\\Scripts\\python.exe \"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\scripts\\verify-windows-subsystem.py\" E:\\Temp\\orbitchat-018-clean-runtime-2jxu13i7\\runtime\\orbitchat.exe E:\\Temp\\orbitchat-018-clean-runtime-2jxu13i7\\runtime\\orbitchat-update.exe",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/windows-clean-runtime.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "pacman -U --noconfirm artifacts/release-0.1.8/arch/orbitchat-rust-0.1.8-1-x86_64.pkg.tar.zst",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --build-info",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --verify-ui",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --verify-media",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify-private-updater-guard.py /usr/bin/orbitchat-rust --public-trust artifacts/release-0.1.8/public-trust.json",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/bin/orbitchat-rust --gpu-probe /workspace/client/native/artifacts/release-0.1.8/arch-installed/gpu-software.png cpu",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "pacman -R --noconfirm orbitchat-rust",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/arch-install-start-uninstall.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --name orbitchat-018-verifier --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current,target=/source,readonly\" --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\static-verifier,target=/export\" --mount type=volume,source=orbitchat-rust-ci-feed-verifier-cargo-3b383aa0b9,target=/cargo --mount type=volume,source=orbitchat-rust-ci-feed-verifier-target-3b383aa0b9,target=/build -e ORBITCHAT_SOURCE_SHA=b7cb377572e93e76ecf3ac76d26568e73aedfdcf -e ORBITCHAT_UPDATE_TRUST_FILE=/source/client/native/artifacts/release-0.1.8/public-trust.json orbitchat-feed-verifier-1.98-musl:local cargo build -p orbitchat-release --release --locked",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/static-verifier.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --name orbitchat-018-verifier --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current,target=/source,readonly\" --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\static-verifier,target=/export\" --mount type=volume,source=orbitchat-rust-ci-feed-verifier-cargo-3b383aa0b9,target=/cargo --mount type=volume,source=orbitchat-rust-ci-feed-verifier-target-3b383aa0b9,target=/build -e ORBITCHAT_SOURCE_SHA=b7cb377572e93e76ecf3ac76d26568e73aedfdcf -e ORBITCHAT_UPDATE_TRUST_FILE=/source/client/native/artifacts/release-0.1.8/public-trust.json orbitchat-feed-verifier-1.98-musl:local cp /build/x86_64-unknown-linux-musl/release/orbitchat-release /export/orbitchat-release",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/static-verifier.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --name orbitchat-018-verifier --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current,target=/source,readonly\" --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\static-verifier,target=/export\" --mount type=volume,source=orbitchat-rust-ci-feed-verifier-cargo-3b383aa0b9,target=/cargo --mount type=volume,source=orbitchat-rust-ci-feed-verifier-target-3b383aa0b9,target=/build -e ORBITCHAT_SOURCE_SHA=b7cb377572e93e76ecf3ac76d26568e73aedfdcf -e ORBITCHAT_UPDATE_TRUST_FILE=/source/client/native/artifacts/release-0.1.8/public-trust.json orbitchat-feed-verifier-1.98-musl:local /export/orbitchat-release --build-info",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/static-verifier.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --network none --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8,target=/release,readonly\" --entrypoint /release/static-verifier/orbitchat-release orbitchat-feed-verifier-scratch:local --build-info",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/static-feed-validation.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --network none --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8,target=/release,readonly\" --entrypoint /release/static-verifier/orbitchat-release orbitchat-feed-verifier-scratch:local verify-manifest --config /release/public-trust.json --manifest /release/signed/native-update-manifest.json",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/static-feed-validation.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --pull=never --network none --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8,target=/release,readonly\" --entrypoint /release/static-verifier/orbitchat-release orbitchat-feed-verifier-scratch:local verify-manifest --config /release/public-trust.json --manifest /release/signed/retained-rollback-manifest.json",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/static-feed-validation.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "\"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\packaged-real-media-a2\\owned-runtime-f9j3814n\\harness\\orbitchat-cb232bc0a039a2e8.exe\" --exact media::pipeline::playback_tests::reported_mp4_decodes_pcm_frames_and_clock_with_one_play_pause --ignored --nocapture --test-threads=1",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/packaged-real-media.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "\"I:\\orbi chat\\.worktrees\\integration-current\\client\\native\\artifacts\\release-0.1.8\\packaged-real-media-a2\\owned-runtime-f9j3814n\\harness\\orbitchat-beae30b112fc116a.exe\" --exact media_ui_tests::responsiveness::reported_mp4_runs_through_verified_http_slint_and_native_controls --ignored --nocapture --test-threads=1",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Evidence/packaged-real-media.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe \"I:\\orbi chat\\.tmp\\release-018-20261008\\verify-packaged-real-media.py\" --expected-archive-sha256 b0747ce628c3abd856fed6d0bab68de62b4db62300b57353fb8ecd19289d5496",
      "environment": "Local release acceptance; no hosted runners",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Evidence/packaged-real-media-initial-failure.json",
      "process_exit_code": 1,
      "reason": "Native real-file test exited 0, but strict whole-host module isolation failed on Windhawk/registered Windows extensions. Retained; revised separate media-runtime gate passed, whole-host isolation remains NOT VERIFIED."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe verify-manifest --config I:\\OrbitChat-Releases\\0.1.8-b7cb377\\Trust\\public-trust.json --manifest I:\\OrbitChat-Releases\\0.1.8-b7cb377\\public-downloads\\native-update-manifest.json",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "public-verification.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\orbitchat-release.exe verify-windows-file --config I:\\OrbitChat-Releases\\0.1.8-b7cb377\\Trust\\public-trust.json --file I:\\OrbitChat-Releases\\0.1.8-b7cb377\\public-downloads\\OrbitChat-Setup-0.1.8-x86_64.exe",
      "environment": "Local release acceptance; no hosted runners",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "public-verification.json",
      "process_exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python I:/orbi chat/.tmp/release-018-20261008/ssh-session.py; JSON op=python,file=server-after.py,sudo=true; remote command: sudo -S -p '' python3 -",
      "environment": "Read-only deployment snapshot on the server; exact input script SHA recorded. No client builds or runtime tests on the server.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server-after-result.json",
      "process_exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Physical output/GPU and original user failure reproduction",
      "environment": "Local release acceptance; no hosted runners",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless outputs and software rendering only; no hardware acceptance claimed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Physical output/GPU and original user failure reproduction",
      "environment": "Local release acceptance; no hosted runners",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless outputs and software rendering only; no hardware acceptance claimed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Interactive Setup installation into real user profile",
      "environment": "Local release acceptance; no hosted runners",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Setup built/OS-signature verified; exact signed ZIP lifecycle tested in isolated portable fixtures. User installation untouched."
    }
  ],
  "limitations": [
    "HOSTED_CI: AUTO-TRIGGERED, NOT USED AS VALIDATION SOURCE. No dispatch, reruns or hosted build/test acceptance.",
    "Physical audio/GPU and the original device stall are not verified. Actual MP4 source tests and packaged-DLL debug harnesses passed; they are not proof of physical output.",
    "Whole-host module isolation is NOT VERIFIED: Windhawk and registered Windows extensions were observed, plus shared System32 CRTs. Media-library paths/hashes were independently enforced. No host extensions or system configuration were changed.",
    "No measured end-to-end update speedup or Windows/Arch performance comparison is claimed. Terminal-history work is removed structurally; independent helper verification remains.",
    "No fresh two-account production/backend/LiveKit scenario in this release follow-up. Source workspace regressions and actual protected loopback media are separately recorded.",
    "Signing uses the existing private-self-signed profile and pinned feed; no public-CA/TSA claim. Private key material is absent from distribution.",
    "Candidate report version provenance was corrected from retained compiler logs: Windows native and Slint actual-file harnesses both compiled0.1.8; full source suites mostly used0.1.7 before the version-only bump. Release packages use exact merged b7cb377 source.",
    "Publication was restricted to immutable client artifacts, signed feed metadata and versioned verifier/staging files; backend/database/Caddy/services unchanged. Historical files preserved."
  ]
}
```
