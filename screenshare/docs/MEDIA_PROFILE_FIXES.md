# Native client media, microphone and profile fixes

Received attachments retain image/audio/video categories before download and preserve recognized suffixes in the verified private cache. Supported media up to 8 MiB preloads in the active chat; larger media has an explicit preview action. Preview downloads do not open Save dialogs. Incoming and outgoing message headers use account usernames.

The microphone check captures PCM with FFmpeg from the selected input, feeds the visible meter and monitors through windowless ffplay. It stops on cancellation, leaving Settings, entering a call, completion or timeout. Linux source resolution excludes speaker-monitor sources; Windows uses the selected friendly DirectShow name. Gradient swatches and profile pills use alpha-masked images in the software renderer. The shared Android callback/UI binding is mirrored.

Executed native regressions: 134 passed, 0 failed, 2 ignored. Tests include actual software-rendered pill corners, owned PNG/WebM/WAV decoding, synthetic PCM meter/ffplay monitoring, attachment categorization/cache suffixes and both message authors.

Tool preparation also initially lacked rustfmt, and an old ffplay -ac parameter was found unsupported during a synthetic probe; rustfmt was installed and the monitor now uses -sample_rate/-ch_layout with bounded probing. These attempts are not counted as passing verification.

## Test Evidence

```json
{
  "version": 1,
  "baseCommit": "273f5c9",
  "testedPatchSha256": "0e2c7457f691975f1bab3ab015b0fedd96584067eba89a7f025d04282ee3cda2",
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"exec\",\"flint-native-verification\",\"cargo\",\"test\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--features\",\"synthetic-media-tests\",\"--lib\",\"--bin\",\"screenshare\",\"--test\",\"live_volume\",\"--test\",\"settings_scroll\",\"--test\",\"call-feedback\",\"--test\",\"chat-history-scroll\",\"--test\",\"emoji-rendering\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-tests-final-evidence.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"exec\",\"flint-native-verification\",\"cargo\",\"test\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--features\",\"synthetic-media-tests\",\"--lib\",\"--bin\",\"screenshare\",\"--test\",\"live_volume\",\"--test\",\"settings_scroll\",\"--test\",\"call-feedback\",\"--test\",\"chat-history-scroll\",\"--test\",\"emoji-rendering\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-tests-evidence.json",
      "reason": "The new rendered-profile regression initially missed a unit-returning closure; corrected before the final native test suite."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"exec\",\"flint-native-verification\",\"cargo\",\"check\",\"--locked\",\"--all-targets\",\"--manifest-path\",\"screenshare/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-check-final-evidence.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "PASS",
      "source": "self-reported",
      "command": "[\"docker\",\"exec\",\"flint-native-verification\",\"rustfmt\",\"--check\",\"--edition\",\"2021\",\"--config\",\"skip_children=true\",\"screenshare/src/audio.rs\",\"screenshare/src/backend.rs\",\"screenshare/src/chat.rs\",\"screenshare/src/profile.rs\",\"screenshare/src/media.rs\",\"screenshare/src/network/file_transfer.rs\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-format-final-evidence.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--mount\",\"type=bind,src=/workspace/OrbitChat,dst=/repo\",\"--mount\",\"type=bind,src=/etc/ssl/certs/ca-certificates.crt,dst=/run/ca.pem,readonly\",\"-e\",\"CARGO_HTTP_CAINFO=/run/ca.pem\",\"-e\",\"SSL_CERT_FILE=/run/ca.pem\",\"-e\",\"CARGO_HOME=/repo/work/cargo\",\"-e\",\"CARGO_TARGET_DIR=/repo/work/target\",\"-e\",\"SDL_AUDIODRIVER=dummy\",\"-e\",\"SDL_VIDEODRIVER=dummy\",\"flint-native-check\",\"cargo\",\"check\",\"--locked\",\"--all-targets\",\"--manifest-path\",\"screenshare/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-check-evidence.json",
      "reason": "Initial container used Clang 19; hermetic libwebrtc requires Clang 21. Corrected in final container."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "FAIL",
      "source": "self-reported",
      "command": "[\"docker\",\"run\",\"--rm\",\"--mount\",\"type=bind,src=/workspace/OrbitChat,dst=/repo\",\"--mount\",\"type=bind,src=/etc/ssl/certs/ca-certificates.crt,dst=/run/ca.pem,readonly\",\"-e\",\"CARGO_HTTP_CAINFO=/run/ca.pem\",\"-e\",\"SSL_CERT_FILE=/run/ca.pem\",\"-e\",\"CARGO_HOME=/repo/work/cargo\",\"-e\",\"CARGO_TARGET_DIR=/repo/work/target\",\"-e\",\"SDL_AUDIODRIVER=dummy\",\"-e\",\"SDL_VIDEODRIVER=dummy\",\"flint-native-check\",\"cargo\",\"check\",\"--locked\",\"--all-targets\",\"--manifest-path\",\"screenshare/Cargo.toml\"]",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-check-3-evidence.json",
      "reason": "Missing std::path::Path import in the attachment classifier. Fixed before final tests/check."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "cargo check --locked --all-targets --manifest-path screenshare/Cargo.toml; cargo test --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib --bin screenshare",
      "environment": "Windows runner unavailable.",
      "artifact": "none — not run",
      "reason": "No Windows compiler/runtime or physical DirectShow microphone in this Linux workspace."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "Settings: select physical microphone, click check, speak and verify visible level plus headphone monitoring; stop test and leave Settings.",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "none — not run",
      "reason": "Repository forbids host microphone/audio/display access; only synthetic headless checks were authorized here."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "result": "FAIL",
      "source": "self-reported",
      "command": "docker run --rm --mount type=bind,src=/workspace/OrbitChat,dst=/repo --mount type=bind,src=/etc/ssl/certs/ca-certificates.crt,dst=/run/ca.pem,readonly -e CARGO_HTTP_CAINFO=/run/ca.pem -e SSL_CERT_FILE=/run/ca.pem -e CARGO_HOME=/repo/work/cargo -e CARGO_TARGET_DIR=/repo/work/target flint-native-check cargo check --locked --all-targets --manifest-path screenshare/Cargo.toml",
      "environment": "Initial isolated Debian 13 container.",
      "artifact": "screenshare/docs/media-profile-evidence/native-check.log",
      "reason": "Initial container omitted libfontconfig1-dev. Installed before subsequent checks; exit 101."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "Android APK build and device playback",
      "environment": "Android SDK/NDK/device unavailable.",
      "artifact": "none — not run",
      "reason": "Mirrored the shared Slint preview callback ABI only; APK/device execution was not run."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "result": "NOT RUN",
      "source": "self-reported",
      "command": "GitHub Actions checks for this commit",
      "environment": "Local execution only.",
      "artifact": "none — not run",
      "reason": "No hosted CI run is claimed by this report."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "result": "SKIPPED",
      "source": "self-reported",
      "command": "network::vault::tests::isolated_profile_keyring_restart_phase; network::vault::tests::isolated_secret_service_roundtrip",
      "environment": "Linux amd64; isolated Debian 13 Docker; Rust 1.99.0, Clang 21.1.8, Slint 1.18.1, FFmpeg 7.1; SDL dummy audio/video; no host media/display mounts; DISABLE_TELEMETRY=1.",
      "artifact": "screenshare/docs/media-profile-evidence/native-tests-final.log",
      "reason": "Two existing ignored tests require an owned isolated session bus and unlocked restartable keyring."
    }
  ],
  "limitations": [
    "Physical microphone monitoring, selected-device identity/permissions, Linux Pulse/PipeWire compatibility and Windows DirectShow capture require device validation.",
    "Small supported media attachments up to 8 MiB preload; larger ones require Load preview. Decoding depends on bundled/installed FFmpeg codec support.",
    "No authenticated end-to-end upload/download server, production account, LiveKit call, Android APK or hosted CI was exercised. Existing authenticated size/hash-verified private downloads are retained.",
    "Two existing keyring tests are ignored when an isolated unlocked desktop session bus is unavailable.",
    "Prior legacy Electron work was preserved locally on legacy-client-fixes and is excluded from this native-client patch and its test counts."
  ]
}
```
