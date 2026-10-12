# Flint 0.2.10: friends, public profiles and media

Friend search now sends the contract's q parameter and trims usernames. A real HTTP regression observes the lookup and recipient_id POST. Public profiles open from contact avatars; images are downloaded with session-bound authorization, size/hash verification and private cache. Request generations discard stale replies; logout clears peer images. Profile colours, styles, avatar and banner synchronize through the backend, including migration of legacy local preferences. Explicit remote avatar removal is not overwritten by stale local settings.

Photograph thumbnails and opened photos use native, bounded image decoding with EXIF orientation and Lanczos downsampling, up to 2048 pixels per axis. Original detail/aspect ratio are preserved within that bound. Legacy cache .bin photos are detected by signature and uncached attachments by MIME. Automatic image preload accepts up to 32 MiB (other media stays at 8 MiB); explicit downloads remain unrestricted. Failed thumbnail decode is retried after a bounded delay. Video frames increased from 960x540 to 1280x720 on desktop and from 480x270 to 960x540 on Android.

Selected palette swatches use an alpha-masked circular renderer and a coloured selection border, with no white pixels in the actual software-renderer regression. Public profiles do not invent online presence. The microphone test uses 10 ms chunks, shorter platform capture buffers and 20 ms meter updates; FFplay terminal stats are disabled. Native and Android microphone publication disable DTX to keep packet flow continuous. Physical microphone/speaker latency and new cross-OS RTC interop are NOT RUN; no millisecond end-to-end reduction is claimed.

Windows client: 70 tests PASS; profile PNG bounds/encoding: 1 PASS; Android ARM64 native build, Java/Kotlin APK build and signature verification PASS. Original failing checks are retained. Linux tests/build/packages and completed publication are in [DELIVERY_0.2.10.md](DELIVERY_0.2.10.md). Backend API/migration and access tests are isolated in the backend owner branch/report. Production ready-upload metadata inspection found 18 ready objects, 2 above 8 MiB, no missing/mismatched actual checksums; original user files were not exported.

## Recorded task timings

Window (first/last recorded commands, not the whole task): 5893.348s; measured command coverage: 835.558s; outside measurements: 5057.790s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| windows-release-fixed | 288.703 | PASS |
| android-native | 110.984 | PASS |
| client-check-initial | 62.125 | FAIL |
| client-regressions-compile | 57.953 | PASS |
| client-final-module-regressions | 51.469 | PASS |
| audio-regressions | 50.344 | FAIL |
| client-social-regressions-final | 48.156 | PASS |
| client-social-ui-regressions | 46.625 | PASS |
| android-gradle-sdk | 45.469 | PASS |
| windows-sign-and-package | 45.469 | PASS |
| client-social-regressions | 41.282 | PASS |
| profile-swatch-actual-ui | 25.313 | FAIL |
| client-check-models-fixed | 21.750 | PASS |
| client-check-ui-fixed | 20.281 | FAIL |
| android-gradle-fixed | 15.312 | FAIL |
| library-profile-codecs | 14.938 | PASS |
| profile-image-regressions | 3.829 | PASS |
| android-sign | 1.953 | PASS |
| android-gradle | 0.797 | FAIL |
| windows-release | 0.032 | FAIL |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"powershell.exe\", \"-NoProfile\", \"-Command\", \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-gradle-fixed.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"powershell.exe\", \"-NoProfile\", \"-Command\", \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-gradle-sdk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-Command\", \"C:\\\\Program Files\\\\Java\\\\jdk-17='I:/ACLib/.tools/jdk17'; ='I:/ACLib/.tools/sdk'; Set-Location screenshare/android/platform; ./gradlew.bat --offline assembleRelease --no-daemon\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-gradle.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/client-social-media/sign-android.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"audio::tests\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\audio-regressions.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-check-initial.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-check-models-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-check-ui-fixed.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-final-module-regressions.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"social_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-regressions-compile.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"social_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-social-regressions-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"social_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-social-regressions.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"social_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\client-social-ui-regressions.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"profile_images::\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\library-profile-codecs.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"profile_images::\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\profile-image-regressions.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"social_selected_swatch\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\profile-swatch-actual-ui.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\windows-release-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"--release\", \"--\", \"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\windows-release.json",
      "reason": "[WinError 2] Nie można odnaleźć określonego pliku"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/client-social-media/package-windows.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\windows-sign-and-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Platform checks",
      "environment": "No supplied process receipt",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No execution receipt for this platform in the selected evidence directory."
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication."
  ]
}
```
