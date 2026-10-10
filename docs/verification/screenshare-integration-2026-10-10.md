# ScreenShare integration — 2026-10-10/11

ScreenShare 0.2.0 replaces the removed client and connects the supplied Rust/Slint
UI to the unchanged OrbitChat backend. Legacy package/process/trust identities
remain for installed updater compatibility. Implementation scope and omissions
are documented in screenshare/README.md.

Independent review found and then verified fixes for stale-session logout and
multi-step requests, snapshot/realtime reconciliation, lazy independent private
downloads, nonce retry/discard, whole-desktop consent, and immediate capture/
microphone cancellation before network cleanup. Final read-only review found no
remaining blockers; runtime results below come from actual executed processes.

Source file hashes: [inventory](screenshare-0.2.0/source-sha256.json). The containing
Git commit binds these files to the report. Earlier failed attempts are preserved
and are not final acceptance. A default cargo suite intentionally ignores live
tests; explicit two-account/two-peer acceptance is recorded separately.

Windows: Rust/Cargo1.98, MSVC static CRT. Linux: owned audited Arch guest,
Rust/Cargo1.99, Docker Desktop Linux engine on Windows. No host display/media or
session bus is mounted. Disposable services: screenshare-accept-20261010,
loopback API38080/storage39000/signaling37880, owned LAN RTC bindings
192.168.1.9:37881TCP/37882UDP. Linux uses credential-free forwarding in the owned
API container namespace; no production/backend service is changed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/final-windows-all-targets-v3.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Owned headless Arch Linux Docker guest, Rust1.99; no display/devices; disposable Compose namespace for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/final-linux-all-targets-v2.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_backend_contract -- --ignored --nocapture --test-threads=1",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/backend-contract-final-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/native-pcm-final-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/backend-ui-final-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "/build/debug/deps/backend_live-fd327ea74f8247ad two_account_backend_contract --ignored --nocapture --test-threads=1",
      "environment": "Owned headless Arch Linux Docker guest, Rust1.99; no display/devices; disposable Compose namespace for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/two_account_backend_contract-final-linux.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "/build/debug/deps/backend_live-fd327ea74f8247ad two_account_native_pcm --ignored --nocapture --test-threads=1",
      "environment": "Owned headless Arch Linux Docker guest, Rust1.99; no display/devices; disposable Compose namespace for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/two_account_native_pcm-final-linux.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Owned headless Arch Linux Docker guest, Rust1.99; no display/devices; disposable Compose namespace for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/backend-ui-final-linux.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example updates-preview",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/updater-ui-final-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example login-preview",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/login-ui-final-windows-v2.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example chat-preview",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/chat-ui-final-windows-v2.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "'C:\\Python312\\python.exe' -m unittest discover -s screenshare/scripts -p test_package_runtime.py -v",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/packager-final-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --workspace --locked --release --manifest-path screenshare/Cargo.toml",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/release-build-windows-v2.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "'C:\\Python312\\python.exe' screenshare/scripts/package-runtime.py stage-windows --binary 'I:\\orbi chat\\screenshare\\target\\release\\screenshare.exe' --helper 'I:\\orbi chat\\screenshare\\target\\release\\orbitchat-update.exe' --output screenshare/artifacts/release-0.2.0/windows-runtime --runtime-directory 'C:\\ProgramData\\chocolatey\\lib\\ffmpeg\\tools\\ffmpeg\\bin'",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-stage-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/scripts/windows-authenticode-sign.ps1 -InputDirectory screenshare/artifacts/release-0.2.0/windows-runtime -PublicTrust screenshare/update-core/update-trust.json -Output screenshare/artifacts/release-0.2.0/windows-signing.json",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/authenticode-sign-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "'C:\\Python312\\python.exe' screenshare/scripts/package-runtime.py zip-windows --input screenshare/artifacts/release-0.2.0/windows-runtime --output screenshare/artifacts/release-0.2.0/OrbitChat-Rust-0.2.0-native-runtime-windows-x86_64.zip",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-zip-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/artifacts/release-0.2.0/windows-runtime/orbitchat.exe --verify-ui",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-ui-probe-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/artifacts/release-0.2.0/windows-runtime/orbitchat.exe --verify-media",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-media-probe-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "'I:\\orbi chat\\screenshare\\target\\release\\orbitchat-release.exe' verify-windows-file --config screenshare/update-core/update-trust.json --file screenshare/artifacts/release-0.2.0/windows-runtime/orbitchat.exe",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-authority-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "'I:\\orbi chat\\screenshare\\target\\release\\orbitchat-release.exe' verify-windows-file --config screenshare/update-core/update-trust.json --file screenshare/artifacts/release-0.2.0/windows-runtime/orbitchat-update.exe",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-helper-authority-windows.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --bin screenshare backend::tests -- --nocapture --test-threads=1",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/review-backend-regression-windows-v2.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --lib session_boundary_tests -- --nocapture --test-threads=1",
      "environment": "Windows x64/MSVC Rust1.98; static CRT; DISABLE_TELEMETRY=1; owned temporary profiles/MemoryVault and disposable Compose for integration",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/review-session-regression-windows-lib-v5.json",
      "reason": "Actual child-process exit 0; see timestamps. Local evidence, not hosted CI."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/backend-ui-windows-v2.json",
      "reason": "Intermediate implementation/fixture failure; corrected before final acceptance. Not final code evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example backend-preview",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/backend-ui-windows.json",
      "reason": "Intermediate implementation/fixture failure; corrected before final acceptance. Not final code evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo check --locked --manifest-path screenshare/Cargo.toml --example app-sounds-preview --example login-preview",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/examples-portability-windows.json",
      "reason": "Intermediate implementation/fixture failure; corrected before final acceptance. Not final code evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/final-windows-all-targets.json",
      "reason": "Unused-import cleanup omitted Command used by Unix date fallback; replaced by portable chrono time formatting, final workspace rerun PASS."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example login-preview",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/login-ui-final-windows.json",
      "reason": "Fake service fixture used an 11-character registration password with production 12-character constraints; fixture corrected and rerun PASS."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --test backend-live two_account_native_pcm -- --ignored --nocapture --test-threads=1",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/native-pcm-windows.json",
      "reason": "Owned Docker SFU advertised unroutable loopback ICE; isolated fixture host-interface candidate corrected and rerun PASS."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --lib session_boundary_tests -- --nocapture --test-threads=1",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/review-session-regression-windows-lib-v2.json",
      "reason": "Intermediate implementation/fixture failure; corrected before final acceptance. Not final code evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --lib session_boundary_tests -- --nocapture --test-threads=1",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/review-session-regression-windows-lib-v3.json",
      "reason": "Intermediate implementation/fixture failure; corrected before final acceptance. Not final code evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml session_boundary_tests -- --nocapture --test-threads=1",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/review-session-regression-windows.json",
      "reason": "Intermediate implementation/fixture failure; corrected before final acceptance. Not final code evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare updates::tests",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/updater-controller-windows-first-blocked.json",
      "reason": "Intermediate invalid public SPKI/UI bindings or pending root application additions; authoritative public trust and final code now pass."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare updates::tests",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/updater-controller-windows-v2.json",
      "reason": "Intermediate invalid public SPKI/UI bindings or pending root application additions; authoritative public trust and final code now pass."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare updates::tests",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/updater-controller-windows.json",
      "reason": "Intermediate invalid public SPKI/UI bindings or pending root application additions; authoritative public trust and final code now pass."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --manifest-path screenshare/Cargo.toml --example updates-preview",
      "environment": "Intermediate local implementation attempt; not final acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/updater-ui-windows-first-failed.json",
      "reason": "Intermediate invalid public SPKI/UI bindings or pending root application additions; authoritative public trust and final code now pass."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Private signed-PE/trust-store fixture tests marked #[ignore] in the default workspace suite",
      "environment": "Windows default cargo tests",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "screenshare/packaging/UPDATER_TEST_EVIDENCE.md",
      "reason": "Three explicit fixtures require exact isolated certificate rosters/signed files; final package has separately executed real OS/publisher verification."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "process::tests::real_user_restart_discards_root_home_and_privileged_environment",
      "environment": "Default headless Linux test guest",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "screenshare/update-helper/src/process.rs",
      "reason": "Requires fresh isolated privileged updater guest and ORBITCHAT_ISOLATED_UPDATER=1; default suite does not provision it."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Physical microphone/speaker/camera/desktop and installed 0.1.14 to 0.2.0 graphical update",
      "environment": "Physical installed Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Task execution uses headless/synthetic tests only; no host GUI/media access."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "Physical X11/Wayland capture/audio/camera and privileged graphical updater restart",
      "environment": "Physical Linux desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No physical Linux desktop/device/display was accessed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub ScreenShare / Headless windows-2022",
      "environment": "Hosted GitHub Actions",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/38090429115",
      "reason": "GitHub check annotations confirm: The job was not started because an Actions budget is preventing further use.",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38090429115"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub ScreenShare / Headless ubuntu-24.04",
      "environment": "Hosted GitHub Actions",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/38090429115",
      "reason": "GitHub check annotations confirm: The job was not started because an Actions budget is preventing further use.",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/38090429115"
    }
  ],
  "limitations": [
    "Local child-process evidence is committed. Hosted Actions jobs did not start: GitHub account Actions budget blocks execution; workflow checks are marked failure without running tests.",
    "Private signing policy is the existing private-self-signed trust, not public CA/SmartScreen acceptance.",
    "No production accounts, OS vault, host GUI/devices, Wayland portal, external-network peer or installed graphical upgrade acceptance.",
    "Supplied UI does not implement the full product MVP; see screenshare/README.md for remaining features.",
    "Backend/server/infra/contracts/deployment and backend CI unchanged; only native feed publication authorized after integration merge."
  ]
}
```
