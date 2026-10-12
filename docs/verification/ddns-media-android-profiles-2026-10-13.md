# DDNS, chat images, Android audio and profile persistence candidate

Base: `d8af75ee920d2da3df1da66c9625bd8517d99c6d` on `integration`.

## Resulting behavior

- Production public LiveKit signaling must use `ghostdrive.zapto.org`. Existing Compose/env examples already use `wss://ghostdrive.zapto.org:9447`. Private service-to-service LiveKit stays on `http://livekit:7880`. `rtc.use_external_ip: true` discovers the current numeric ICE address; a DNS hostname must not be placed in `rtc.node_ip`.
- Profile selection and authenticated profile downloads are copied atomically to immutable PNG files under each account's persistent `profiles/<account>/images` directory before their paths enter profile JSON. Restarting or updating the client no longer relies on the lifetime of a picker/download tempfile. Shared loading sniffs image content, including legacy `.bin` files. A remotely configured banner is not downgraded while waiting for its download.
- Both clients use the same aspect-preserving image preview policy (up to 2048 pixels, without enlarging smaller images); opening media still decodes the original. Android previews include additional attachments, and image previews use the bounded Rust image decoder with EXIF orientation rather than a fixed 960×540 bitmap.
- Android waits for the microphone permission callback and continues the same call, while receive-only connections do not request recording permission. Call cancellation/epoch checks guard permission and microphone publication continuations. Microphone publication failures are checked, and mute state follows the actual SDK publication.
- Android enables WebRTC's low-latency audio mode and Opus DTX/RED. The separate microphone tester is stopped before a call uses recording and cannot be restarted while connected.

## Static source verification

Inspected LiveKit Android `v2.29.0` `LiveKit.create`, `RoomOptions`, `LocalParticipant.setMicrophoneEnabled`, `Participant.isMicrophoneEnabled`, `AudioOptions.javaAudioDeviceModuleCustomizer`, and its WebRTC 144 dependency. `JavaAudioDeviceModule.Builder.setUseLowLatency` exists and defaults to disabled in WebRTC `m144_release`. This is API/source inspection, not compilation or runtime evidence.

Regression code covers fixed-IP public LiveKit rejection, persistent images after source cleanup, sharp small-image previews, and large-image aspect ratio. The existing original-media regression now expects a 2048×1152 inline preview for its 3840×2160 fixture. None of these tests has been executed in this chat.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Windows headless runner unavailable in this chat",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Managed executor failed during startup; no shell/toolchain was available."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Linux managed executor failed during startup",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Managed executor failed to query executor configuration capabilities."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q tests/unit/test_config.py",
      "environment": "Backend test container unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No ready executor or Docker runtime; baseline and changed tests could not be run."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff format --check . && ruff check . && pyright && python -m pytest -q",
      "environment": "Backend test container unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No ready executor; full quality gate not executed."
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 check --locked --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android",
      "environment": "Android NDK/Rust toolchain unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No ready executor; shared Rust and Android adapter changes are not compiled."
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "./gradlew :app:compileReleaseKotlin :app:compileReleaseJavaWithJavac",
      "environment": "screenshare/android/platform; Android SDK unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No ready executor/Android SDK; no APK was built."
    },
    {
      "platform": "Android",
      "kind": "manual",
      "area": "integration",
      "command": "1. Join VC with RECORD_AUDIO revoked and grant permission. 2. Verify microphone publication and mute/unmute. 3. Deny permission and cancel during the prompt. 4. Join receive-only without permission. 5. Start microphone test, then join VC. 6. Measure two-peer speech delay over Wi-Fi and mobile data. 7. Unmute, deny permission, and verify there is no automatic reprompt. 8. Unmute then mute while the permission prompt is pending and verify it never enables a superseded request.",
      "environment": "Physical Android phone and second authorized peer unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No physical device or authorized test media connection available."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "1. Upload custom avatar and banner. 2. Exit, restart, and update installed app while retaining the account data directory. 3. Verify own and peer avatars. 4. View a high-resolution image inline and open its original.",
      "environment": "Installed Windows app unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No Windows executor or installed-client acceptance environment."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "1. Upload custom avatar and banner. 2. Exit, restart, and update installed app while retaining the account data directory. 3. Verify own and peer avatars. 4. View a high-resolution image inline and open its original.",
      "environment": "Installed Linux app unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Managed Linux executor failed to start."
    }
  ],
  "limitations": [
    "Candidate changes only; do not claim green build or successful deployment.",
    "No runtime, physical Android, Windows/Linux package, production network, or end-to-end latency acceptance was performed.",
    "The production examples already use wss://ghostdrive.zapto.org:9447; the new validation rejects stale fixed-IP public signaling URLs. ICE still needs dynamically discovered numeric transport addresses and open RTC ports.",
    "The uploaded Sediment text could not be downloaded because no execution workspace became ready; implementation scope follows the explicit chat request.",
    "No installer/APK or production configuration was published.",
    "Initial GitHub Actions jobs failed before any steps ran. Logs were unavailable; the cause could not be retrieved through supported connector endpoints."
  ]
}
```

## Review follow-ups and CI startup

Standards review found no confirmed blocking regression. Spec review found an Android AVIF fallback regression and repeated permission requests after failed unmute; both were corrected before the final candidate. Android retains native image decoding when the bounded Rust decoder does not support the device's format. Requested and actual mute state are tracked separately, failure is delivered once per request, the UI restores actual mute state after failure, and stale permission continuations cannot enable a superseded mute intent.

The initial candidate `fb6a48cce78cb6ead5c401535d5080043526fa7e` triggered these workflows, all of which failed before test steps ran:

- [ScreenShare Windows/Linux](https://github.com/socir9/OrbitChat/actions/runs/38316418521): failed jobs; queried Windows job had an empty steps list.
- [Backend](https://github.com/socir9/OrbitChat/actions/runs/38316418645): failed job; empty steps list and log endpoint returned BlobNotFound.
- [Compose](https://github.com/socir9/OrbitChat/actions/runs/38316418434): failed check.
- [Evidence format](https://github.com/socir9/OrbitChat/actions/runs/38316418559): failed check.

No build/test result was produced. Check annotations were not accessible through supported connector endpoints; no billing, runner or code-failure cause is inferred. GitGuardian reported no detected secrets for that initial commit; this does not establish functional correctness.
