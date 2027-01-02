## Summary

Eighteen JVM tests use the real RealtimeBridge request and session handling with a virtual scheduler, Robolectric API 35 and controlled SDK boundaries. They cover connection errors, media defaults, interruption and release of suspended publications. No real device, account or public network is used. A test fixture error in the first captor setup was corrected before the final measurement.

The debug report for 8d0d41ce (artifact 18455141126) covered 677/832 lines and 680/1054 branches of the same RealtimeBridge.kt source. The focused run hit 614 lines and 434 branches, including 105 previously missed lines and at least 78 additional branch outcomes. These local line sets are compared only for prioritization. CI uses its own exact revision.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\gradlew.bat --no-daemon --max-workers=2 --console=plain --offline :compose:app:testDebugUnitTest --tests dev.flint.RealtimeBridgeSessionTest :compose:app:jacocoDebugUnitTestReport",
      "environment": "Windows Robolectric API 35. After restoration, 18 passed with zero skips, exit 0 in 29.58s.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/audits/coverage-android11.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\gradlew.bat -I E:/Temp/flint-android11/mutation.gradle --no-daemon --max-workers=2 --console=plain --offline :compose:app:testDebugUnitTest --tests dev.flint.RealtimeBridgeSessionTest.successfulJoinAppliesMediaDefaultsAndStartsWithInputDisabled :compose:app:jacocoDebugUnitTestReport",
      "environment": "Windows, controlled isolated copy of the compiled class, exit 1.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/audits/coverage-android11.md",
      "reason": "Raising the audio bitrate ceiling to 320001 produced 320001 where 320000 was required. Original bytecode and source left untouched. The clean command ran without the mutation script."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "./gradlew --no-daemon :compose:app:testDebugUnitTest :compose:app:testReleaseUnitTest",
      "environment": "GitHub Actions ubuntu-24.04",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none before PR creation",
      "reason": "The local environment is Windows. See the attached hosted checks for Linux execution."
    }
  ],
  "limitations": [
    "No physical Android hardware, microphone or actual SDK network session. Local logs and mutation data are not included in Git."
  ]
}
```
