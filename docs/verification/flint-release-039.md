## Flint 0.2.39

- Keep GPU input cadence independent of observed WebRTC FPS. Preserve bitrate adaptation and keyframe requests. At second 12 the AV1 receiver decoded 15 frames before and 60 after the fix on a synthetic 1080p60 stream.
- On Android request built-in mic once for explicit call start or acceptance, subject to OS permission. Keep the connection notice separate from message alerts, link channel settings and avoid reposting on resume.
- Refresh open peer cards on desktop and selected conversations and friends on Android on profile changes.
- Bump desktop and Android versions (20239). No server or protocol change.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare -- delivery_profile_avatar_refresh_and_logout_images repair_profile_reloads_keep_contact_and_dialog_file_alive",
      "environment": "Windows AMD, local SFU and synthetic frames for encoder trials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "desktop.log / 2 profile tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --release --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib gpu_encoder::tests",
      "environment": "Windows AMD, local SFU and synthetic frames for encoder trials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "unit.log / 4 passed, 2 ignored (hardware tests opt-in)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --release --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib gpu_encoder::tests::hardware_frames_reach_a_real_receiver -- --ignored --nocapture",
      "environment": "Windows AMD, local SFU and synthetic frames for encoder trials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "fixed.log / AV1 59.8 fps; repeat.log 60.0 fps"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --release --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib gpu_encoder::tests::hardware_frames_reach_a_real_receiver -- --ignored --nocapture",
      "environment": "Windows AMD, local SFU and synthetic frames for encoder trials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "h264.log / H.264 59.7 fps"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradle --offline --max-workers=2 -PflintLocalStack=true -PflintLocalApi=http://127.0.0.1:39137/api/v1/ :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest",
      "environment": "screenshare/android/kotlin, Gradle 8.11.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "emu-build.log, 45 JVM tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.MessageLifecycleTest,dev.flint.MessageNotifierTest,dev.flint.IncomingCallLifecycleTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Android x86_64 emulator, loopback",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "emu.txt, 3 passed"
    },
    {
      "platform": "Linux",
      "area": "client",
      "kind": "automated",
      "source": "self-reported",
      "command": "cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "Linux",
      "result": "NOT RUN",
      "artifact": "none",
      "reason": "Focused regression suite on Windows. Linux package built separately after merge."
    }
  ],
  "limitations": [
    "Local functional checks on fixes before version bump, base 685275e1. No physical phone/mic or public call. Synthetic AV1 baseline did not reproduce 4 FPS exactly.",
    "CI NOT RUN at authoring. Signing, release packaging and server activation are separate steps."
  ]
}
```
