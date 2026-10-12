# Android UI repair 0.2.8

Base: integration 61c036f00eeb3ed86246cec2b2220488a11a398e. Branch: fix/android-ui-audit.

The Add friend, profile color and call picker dialogs exceeded a keyboard-sized
viewport. Their existing contents now scroll within a bounded panel. Compact
navigation reserves room for a complete destination row; its menu icon uses SVG
instead of a missing font glyph. The empty-conversation icon has an explicit
position and its placeholder hides when space is insufficient.

Media overlays now intercept navigation taps. Android attachment fetch callbacks
are connected to the existing Hub contract, and index 0 saves the main attachment.
Manual preview downloads open when ready; automatic preloads stay quiet. Progress
and thumbnail updates preserve message delegates. Opening/dismissing media resets
playback state and invalidates stale events, including when switching to an image.
Thumbnail caches exclude empty and off-screen paths.

Android release version is 0.2.8 / 20208, dev.flint, arm64-v8a, minSdk 28, with the
existing APK signer. Backend contracts are unchanged. Publication/readback is
recorded separately after activating the update feed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo run --offline --locked --manifest-path screenshare/android/preview/Cargo.toml -- --ui-audit \"I:/orbi chat/.codex/android-ui-audit-0.2.8/evidence/before\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-ui-before.json",
      "exit_code": 1,
      "raw_log_sha256": "5633dc13dd7f906a8b863bacff3b2afd3d01f88966a5a6069e0ebad909ddc8bd",
      "reason": "Expected baseline failure: four existing UI controls are obscured or outside the keyboard-sized viewport."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo run --offline --locked --manifest-path screenshare/android/preview/Cargo.toml -- --ui-audit \"I:/orbi chat/.codex/android-ui-audit-0.2.8/evidence/after-layout\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-ui-after-layout.json",
      "exit_code": 0,
      "raw_log_sha256": "1d0990fc8d95f47dbf051adb2efe46a50eecda0999ad3c3d0c52310d5394a926"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo run --offline --locked --manifest-path screenshare/android/preview/Cargo.toml -- --ui-audit \"I:/orbi chat/.codex/android-ui-audit-0.2.8/evidence/after\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-ui-after.json",
      "exit_code": 0,
      "raw_log_sha256": "0a6503bb1775f91ffaffc848bcede86a2b391878cc1ff27dc731f98b69419734"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo run --offline --locked --manifest-path screenshare/android/preview/Cargo.toml -- --ui-audit \"I:/orbi chat/.codex/android-ui-audit-0.2.8/evidence/final\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-ui-final.json",
      "exit_code": 0,
      "raw_log_sha256": "8a2297d4824e678d2c07a582281b410e19e7b6d24cdc2f306d20d37f91dd9b94"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-native.json",
      "exit_code": 0,
      "raw_log_sha256": "d0f686cc108ca03369e96ee39dde9a5578f996d63475d4060bf5722c5e16d23c"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-native-final.json",
      "exit_code": 0,
      "raw_log_sha256": "990782496ff115ea5d2da976da767166f183947b97258c9ae135b1c50f872bf5"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-gradle.json",
      "exit_code": 0,
      "raw_log_sha256": "0714c1efadd2469f5680458daad0a7bbf1019c513506fd596cf482c6b7f55b38"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File \"I:/orbi chat/.codex/android-ui-audit-0.2.8/sign-android.ps1\"",
      "environment": "Windows host; Android Slint software renderer or Android ARM64 cross-build; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/android-signing.json",
      "exit_code": 0,
      "raw_log_sha256": "27680f62177a43590048c7d64a418d7f26d808d423094235c15b6479449022b9"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Inspect synthetic contact-sheet.png rendered from the Android Slint UI at 320x568, 844x390, 390x280 and the 390x844 media overlay. Confirm visible navigation icon, non-overlapping empty state, dialog scroll access and media overlay ordering.",
      "environment": "Headless software renderer; no native window, phone, microphone, camera or user data",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "evidence/android-ui-0.2.8/contact-sheet.png"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Desktop client tests/build",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "This task targets Android; user authorized only the bounded Android UI audit."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Desktop client tests/build",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No Linux suite or desktop rebuild authorized in this Android task."
    },
    {
      "platform": "Android",
      "kind": "manual",
      "area": "client",
      "command": "Physical-device installation, keyboard and MediaPlayer playback",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No physical phone/IME/native decoder exercise authorized; viewport simulation does not validate JNI or playback."
    },
    {
      "platform": "GitHub Actions",
      "kind": "automated",
      "area": "client",
      "command": "Hosted CI",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Not triggered; local process receipts are not CI evidence."
    },
    {
      "platform": "Backend",
      "kind": "automated",
      "area": "backend",
      "command": "Backend integration tests",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No backend contracts or code changed; network/download integration not exercised."
    }
  ],
  "limitations": [
    "Only the explicitly authorized short headless UI review was run; no broad suite.",
    "Keyboard behavior is represented by a reduced viewport, not a physical Android IME.",
    "Synthetic attachment callbacks prove UI dispatch; authenticated download, native Save and real decoder playback were not exercised.",
    "Shared chat adapter changes compile for Android; Windows/Linux binaries remain the prior published builds.",
    "Original raw logs and PPM images retained in I:/orbi chat/.codex/android-ui-audit-0.2.8/evidence; tracked text logs normalize whitespace only."
  ]
}
```
