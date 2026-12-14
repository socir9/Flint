# Flint ZIP UI restoration on integration — 2026-10-11

Restores the supplied desktop and phone UI layouts, controls, menus, text, theme editor, original scrolling, single-attachment composer, twelve-hour timestamps, codec choices and launcher artwork. Windows and Linux share the desktop source; Android uses the supplied phone layout. Archive documentation was treated as reference information, not action instructions.

Reference: `flint-gui.zip`, SHA-256 `b6494d4eb457deac7e86055ee9f7c0ad69e3502bdd6b8363c88a6d51d6bbc2a6`. Base integration commit: `bb58b87fa7eec45779d8ed158641092852debf76`.

Production entrypoints retain the existing real AuthAdapter/ChatAdapter/Hub, authenticated API/WebSocket/RTC, credential stores and update verification. The production API default remains `https://ghostdrive.zapto.org/api/v1/`. No server, contracts or production data were changed. UI supplements retain async send protection, server history anchoring, remote attachment fetching, remote call frames/error feedback and verified-update installation. Existing SVG emoji and circular-avatar renderer adapters remain because software rendering cannot reproduce Qt color-font/rounded-clip support directly. See `screenshare/tests/flint-parity/README.md` for reproduction and scope.

## Results

- 144 original assets/unchanged source files match the uploaded archive; 12 UI files contain transport/renderer supplements.
- 90 headless pixel comparisons passed: 15 states at 1100×740, 720×560, 390×844, 360×780, 844×390 and 800×1200. Coverage includes all pages, dialogs, light/custom themes, settings scroll and reference mouse/keyboard behavior. Layout fixtures compare the same renderer and state; initialized color emoji/avatar behavior is tested separately.
- Native regression suites: 120 passed, zero failed, two existing credential-session tests ignored. Includes colored emoji, server-history scroll anchoring, live volume controls and call feedback.
- `cargo check --locked --all-targets` passed. Changed Rust files pass formatting checks; unrelated pre-existing `src/audio.rs` recursive formatting differences were left untouched.
- Actual existing FastAPI/Postgres/Redis server plus real client AuthAdapter/ChatAdapter passed login, history, send, edit, delete, realtime, independent peer readback, relogin, logout/reset and unrelated-account isolation using owned synthetic accounts. Storage and media services were not exercised.

Earlier failed attempts are retained below. Final results come from child-process exit codes in local manifests; these are local execution evidence, not hosted CI attestations. Test source hashes are in `screenshare/docs/flint-zip-evidence/tested-source-sha256.json`. Logs contain synthetic fixtures only.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"python3\",\"screenshare/scripts/check-flint-reference.py\",\"/workspace/attachments/a28fa25d-7536-43b1-8b56-3a4d730e3c34/flint-gui.zip\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/reference-assets.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-reference/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/flint-parity-snapshots\",\"flint-ui-tests\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/tests/flint-parity/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/parity.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"CARGO_PROFILE_TEST_DEBUG=0\",\"-e\",\"CC=clang-21\",\"-e\",\"CXX=clang++-21\",\"-e\",\"SDL_AUDIODRIVER=dummy\",\"-e\",\"SDL_VIDEODRIVER=dummy\",\"flint-ui-tests\",\"cargo\",\"test\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--features\",\"synthetic-media-tests\",\"--lib\",\"--bin\",\"screenshare\",\"--test\",\"live_volume\",\"--test\",\"settings_scroll\",\"--test\",\"call-feedback\",\"--test\",\"chat-history-scroll\",\"--test\",\"emoji-rendering\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/native-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"CC=clang-21\",\"-e\",\"CXX=clang++-21\",\"flint-ui-tests\",\"cargo\",\"check\",\"--locked\",\"--all-targets\",\"--manifest-path\",\"screenshare/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/check-all-targets.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"--network\",\"container:flintzip-chat-api-1\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"CC=clang-21\",\"-e\",\"CXX=clang++-21\",\"-e\",\"SCREENSHARE_TEST_DISPOSABLE=1\",\"-e\",\"SCREENSHARE_TEST_API=http://127.0.0.1:8000/api/v1/\",\"-e\",\"SCREENSHARE_TEST_STORAGE_ORIGIN=http://127.0.0.1:9000/\",\"-e\",\"SCREENSHARE_TEST_MEDIA_ORIGIN=ws://127.0.0.1:7880/\",\"flint-ui-tests\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--example\",\"backend-preview\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/backend-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"env\",\"CARGO_HOME=/workspace/work/cargo\",\"RUSTUP_HOME=/workspace/work/rustup\",\"PATH=/workspace/work/cargo/bin:/home/agent/.local/bin:/opt/codex/runtimes/codex-primary-runtime/dependencies/bin/override:/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin:/opt/codex/runtimes/codex-primary-runtime/dependencies/node/bin:/opt/codex/runtimes/codex-primary-runtime/dependencies/bin:/opt/codex/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/home/agent/.local/bin:/opt/codex/runtimes/codex-primary-runtime/dependencies/bin/fallback\",\"rustfmt\",\"--check\",\"--config\",\"skip_children=true\",\"--edition\",\"2021\",\"screenshare/src/backend.rs\",\"screenshare/src/capture.rs\",\"screenshare/src/capture_settings.rs\",\"screenshare/src/chat.rs\",\"screenshare/src/emoji.rs\",\"screenshare/src/profile.rs\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/format-changed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"CARGO_PROFILE_TEST_DEBUG=0\",\"-e\",\"CC=clang-21\",\"-e\",\"CXX=clang++-21\",\"-e\",\"SDL_AUDIODRIVER=dummy\",\"-e\",\"SDL_VIDEODRIVER=dummy\",\"flint-ui-check21\",\"cargo\",\"test\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--features\",\"synthetic-media-tests\",\"--lib\",\"--bin\",\"screenshare\",\"--test\",\"live_volume\",\"--test\",\"settings_scroll\",\"--test\",\"call-feedback\",\"--test\",\"chat-history-scroll\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/native-tests-initial.json",
      "reason": "Initial image lacked FFmpeg; rebuilt the isolated test image, final native-tests run passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-reference/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/flint-parity-snapshots\",\"flint-ui-check21\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/tests/flint-parity/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/parity-initial.json",
      "reason": "Initial test harness asserted keyboard focus behavior absent in the supplied reference; corrected to compare reference semantics."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-reference/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/flint-parity-snapshots\",\"flint-ui-check21\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/tests/flint-parity/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/parity-scroll-fixture.json",
      "reason": "Compared mismatched initial scroll fixtures; synchronized the opened-conversation scroll signal."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-reference/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/flint-parity-snapshots\",\"flint-ui-tests\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/tests/flint-parity/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/parity-mobile-font-path.json",
      "reason": "Phone UI referenced a desktop-only derived font path; corrected to the shared renderer fallback font."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-reference/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/flint-parity-snapshots\",\"flint-ui-tests\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/tests/flint-parity/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/parity-layout-timing.json",
      "reason": "Reference lazy layout required a warmup draw before the common scroll signal; test fixture corrected."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--user\",\"1000:1000\",\"-v\",\"/workspace:/workspace\",\"-v\",\"/etc/ssl/certs/ca-certificates.crt:/run/combined-ca.pem:ro\",\"-e\",\"SSL_CERT_FILE=/run/combined-ca.pem\",\"-e\",\"CARGO_HTTP_CAINFO=/run/combined-ca.pem\",\"-e\",\"CARGO_BUILD_JOBS=4\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-reference/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/flint-parity-snapshots\",\"flint-ui-tests\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"screenshare/tests/flint-parity/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/flint-zip-evidence/parity-landscape-hit-target.json",
      "reason": "Test click coordinate omitted the reference card minimum top margin in landscape; corrected harness coordinate."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "Native Windows client build and execution",
      "environment": "Runner unavailable",
      "artifact": "screenshare/docs/FLINT_ZIP_PARITY.md",
      "reason": "Windows toolchain/runner unavailable."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "Android APK build and physical-device UI/RTC checks",
      "environment": "Runner unavailable",
      "artifact": "screenshare/docs/FLINT_ZIP_PARITY.md",
      "reason": "Android SDK/NDK/Gradle and attached device unavailable."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "Full compose.test.yml MinIO/LiveKit acceptance and production server login",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/FLINT_ZIP_PARITY.md",
      "reason": "Pinned MinIO image registry access denied; no production credentials or device media used."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "SKIPPED",
      "source": "self-reported",
      "command": "Secret Service/keyring isolated-session tests",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99, Slint 1.18.1 software renderer, Clang 21, FFmpeg; no host GUI/media.",
      "artifact": "screenshare/docs/FLINT_ZIP_PARITY.md",
      "reason": "Two existing tests are ignored; an isolated unlocked session bus is unavailable."
    }
  ],
  "limitations": [
    "90 pixel comparisons compile both UIs under the same software renderer and synthetic layout state. This does not establish equality to the archive Qt renderer or all device/runtime behavior.",
    "Windows execution/build and Android APK/device execution were not run; Windows toolchain and Android SDK/NDK/Gradle are unavailable in this environment.",
    "Real API/WS adapter exercise used isolated synthetic accounts and MemoryVault; production endpoint, OS credential vault, MinIO uploads, LiveKit/SFU calls, physical capture/audio and updater installation were not exercised.",
    "Full disposable backend stack was blocked by registry denial of pinned MinIO images. The existing API/Postgres/Redis stack was tested independently.",
    "Existing native transport capability limits remain: exposing original codec/audio/gain controls does not add unsupported system audio, gain or VP9 transmission; native codec fallback is preserved.",
    "Two existing Secret Service/keyring tests were ignored because they require an isolated unlocked desktop session bus. No hosted CI run is claimed."
  ]
}
```
