# Flint 0.2.9 release evidence

Published: both native and Android feeds select 0.2.9. Server and public HTTPS reads matched all 13 files; prior 0.2.8 payloads remain available.

Source: `0ffaec1d183b904dcc8ce57bf9a615d75a3d4419`, based on integration `41c3951`.
Windows native runtime ZIP, Arch regular package and legacy updater bridge, and Android ARM64 APK (dev.flint, versionCode 20209).
Existing Windows/private metadata and Android signing identities are retained.
Native metadata signature was independently verified by the release verifier. Android apksigner v3 verification passed; APK identity, ABI and native library correspondence were checked.

The first publication dry-run failed because the staging release directory lacked its manifest copy. The live feed stayed at 0.2.8. The corrected dry-run passed with the exact same signed manifest and artifact bytes. Parent directory ownership is restored by the publication wrapper even on failure.

Original process logs are preserved as `.log.gz` beside their JSON exit-status receipts. PR #169 merged to integration as `681fe8fa0bc9f5caa94a5219e7c15bc155ada6c0`; its source payload matches the release source commit. Hosted Windows/Linux jobs did not start because the GitHub Actions budget prevents further use: https://github.com/socir9/OrbitChat/actions/runs/38273881185 . The budget annotations are retained in `release-0.2.9-evidence/ci-budget.json`; this is not a CI pass.

Downloads: https://ghostdrive.zapto.org/native/downloads/0.2.9/

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `OrbitChat-Rust-0.2.9-native-runtime-windows-x86_64.zip` | 197092195 | `17411393af2f1ad6b90384d0c4866a7e14b1717a7d33c52412d943663e815713` |
| `orbitchat-rust-0.2.9-1-x86_64.pkg.tar.zst` | 34015989 | `e03e09aadbbda8e818db47c555d4ff52a625fa1282d963927e6304558d1a3867` |
| `flint-chat-0.2.9-2-x86_64.pkg.tar.zst` | 67824477 | `a81d41396eb224b93c2dc0e249cc6e673890b64f104728a1e6d30bdd0f00ede2` |
| `Flint-0.2.9-arm64.apk` | 62403274 | `e8d1bdb9415f5186a9a1d587becc19438a66e7e45eeea475324224ec6420b8c7` |
| `native-update-manifest.json` | 988 | `ab56f32449f9cff7547df83508dbd2506358ed7df68d2df152f57e46d7d291e0` |
| `mobile-update-manifest.json` | 427 | `0f45c605eacca9d7d755cb84eb2e2c413a43061d9252db8dd72c3a79eb17b09e` |
| `SOURCE.json` | 313 | `cece6aa84675db34908f709f501354a335b2e5c4e0c52a35031694a3814fecaf` |
| `SHA256SUMS.txt` | 694 | `a0db0c2c88ec9b1c1a7b9cc9c4b9456b1e3e3d757f249557e2c22b3d4939c5b1` |
| `download-index.html` | 884 | `02661691393e7b5f6285d776294dd8109ccabe8247704e585b526fcebace3866` |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/package-windows.ps1\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/windows-packaging.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.9/arch-runtime\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.9/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.9/arch-package\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.9/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.9/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/linux-updater-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/android-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"powershell.exe\", \"-NoProfile\", \"-Command\", \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/android-gradle.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/sign-android.ps1\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/android-signing.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/sign-manifest.ps1\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/native-signing.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/protected-publish.py\", \"dry-run\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/native-dry-run.json",
      "reason": "Staging omitted the immutable directory copy of the signed manifest. Added the exact signed bytes; next dry-run passed. Live feed was unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/protected-publish.py\", \"dry-run\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/native-dry-run-complete.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/protected-publish.py\", \"activate\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/native-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/android/publish-android.py\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/android-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/protected-publish.py\", \"extras\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/extras-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/readback.py\", \"server\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/server-readback-process.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/readback.py\", \"public\"]",
      "environment": "Windows; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/public-readback-process.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-audio-0.2.9-20261012/stop-fixture.py\"]",
      "environment": "Linux; local process receipt; no host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.9-evidence/fixture-stop.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Physical microphone/speaker and visible GUI acceptance",
      "environment": "No device access",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "CROSS_PLATFORM_AUDIO_0.2.9.md",
      "reason": "User requested synthetic audio; host devices excluded."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Physical microphone/speaker and visible GUI acceptance",
      "environment": "No device access",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "CROSS_PLATFORM_AUDIO_0.2.9.md",
      "reason": "User requested synthetic audio; host devices excluded."
    }
  ],
  "limitations": [
    "Physical microphone/speaker and visible GUI acceptance NOT RUN on Windows or Linux; real cross-OS synthetic PCM evidence is in CROSS_PLATFORM_AUDIO_0.2.9.md.",
    "Android ARM64 release compiled and signature/identity checked; Android audio interoperability and physical phone acceptance NOT RUN in this task.",
    "Hosted CI is separate from local process evidence. Production backend was not deployed; the interop fixture used isolated current backend code.",
    "Release source commit 0ffaec1d183b904dcc8ce57bf9a615d75a3d4419; later commits contain evidence only. Synthetic-media-tests excluded from production payloads."
  ]
}
```
