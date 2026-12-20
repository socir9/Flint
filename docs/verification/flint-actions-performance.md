## Summary

- Seed trimmed Windows and Linux Cargo dependencies from a successful manual main build. Keep PR restores read-only and add Clippy correctness checks on both platforms.
- Run ARM64 library validation, both Android JVM suites and headless Slint/JNI regressions in parallel. Require nonempty JUnit results for each app. Cancel superseded Android PR runs.
- Restore downloaded Gradle modules and the wrapper for Android and CodeQL. Compile application, unit and instrumentation sources during JVM analysis. Android CI assembles and verifies the debug APKs. Keep compiled Gradle outputs out of the cache.
- Overlap the backend and storage image builds and require both groups to finish successfully. Cancel superseded evidence checks.
- Distinguish the active multi-language CodeQL workflow from historical Default Setup. Skip packaging the source archive in the disposable Rust database. Preserve SARIF backups, main-only scheduling, the two-hour timeout, 38 Rust queries and existing category keys.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 clippy --locked --offline --workspace --manifest-path screenshare/Cargo.toml --all-targets --no-deps -- -D clippy::correctness",
      "environment": "Windows, Rust 1.98.0, synthetic data",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "desktop-clippy.json (local)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --all-targets --no-fail-fast",
      "environment": "Windows, Rust 1.98.0, synthetic data",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "preview-198.json (local)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradlew.bat --offline --no-daemon --continue :compose:app:testDebugUnitTest :platform:app:testReleaseUnitTest",
      "environment": "Windows JDK 17 offline",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "android-jvm.log (local)",
      "reason": "The Google Services Gradle plugin was absent from the local cache. Retried with network access."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradlew.bat --no-daemon --continue :compose:app:testDebugUnitTest :platform:app:testReleaseUnitTest",
      "environment": "Windows JDK 17, SDK 35",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local JUnit XML, 46 Compose and 137 platform tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "actionlint -config-file labels.yaml .github/workflows/*.yml",
      "environment": "Windows, custom runner labels",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local workflow lint, exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "gh workflow run rust-codeql-trial.yml --ref main -f mode=full",
      "environment": "Private Linux host with the merged revision",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "None before merge",
      "reason": "Only trusted main can reach this runner."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "gh workflow run backend.yml --ref main",
      "environment": "Hosted Ubuntu with isolated test containers",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "None locally",
      "reason": "Hosted backend verification runs on this PR. Local validation used simulated build failures."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo +1.98.0 test --locked --manifest-path screenshare/android/preview/Cargo.toml --all-targets --no-fail-fast",
      "environment": "Ubuntu PR 78ec0bb5",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/Flint/actions/runs/50685971239/job/156402029713",
      "reason": "Missing fontconfig development files. Install native Slint dependencies before building."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "./gradlew --no-daemon --continue :compose:app:testDebugUnitTest :platform:app:testReleaseUnitTest",
      "environment": "Ubuntu PR 78ec0bb5",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/Flint/actions/runs/50685971239/job/156402029656",
      "reason": "A virtual deadline raced the real audio teardown executor. Keep the 5 second bound on a real dispatcher."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradlew.bat --offline --no-daemon --continue :compose:app:assembleDebug :compose:app:testDebugUnitTest :platform:app:testReleaseUnitTest",
      "environment": "Windows JDK 17 after the test fix",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-jvm-final.log (local). Platform suite executed, Compose up to date."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradlew.bat --no-daemon --no-build-cache assemble testClasses :compose:app:compileDebugAndroidTestKotlin :platform:app:compileReleaseAndroidTestJavaWithJavac",
      "environment": "Windows JDK 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "classes.log (local). Device tests compiled only."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python -B .github/scripts/check_android_apks.py",
      "environment": "Windows SDK 35, debug APKs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Verified version 0.2.50 (20250) across arm64-v8a, armeabi-v7a and x86_64 locally."
    }
  ],
  "limitations": [
    "No physical Android device, host capture, signing, production deployment or emulator run.",
    "Local headless and workflow validation cannot certify hosted performance. Compare fresh runner timings after merge."
  ]
}
```

## Contract/coordination updates

Run Android and ScreenShare manually on main to populate dependency caches after eviction or a lockfile change. Each PR still compiles and tests its own sources. Integration and the system-managed workflows retain their respective entry points.

## Acceptance criteria and remaining limitations

Compare the post-merge runs with the [desktop](https://github.com/socir9/Flint/actions/runs/50682668644), [Android](https://github.com/socir9/Flint/actions/runs/50682662863), [backend](https://github.com/socir9/Flint/actions/runs/50682665740) and [Rust](https://github.com/socir9/Flint/actions/runs/50681316399) baselines. Confirm cache restores and Code Scanning processing separately. A cold build includes cache creation and the new test work.
