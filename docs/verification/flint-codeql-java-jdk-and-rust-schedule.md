## Summary

Fix the CodeQL `Analyze (java-kotlin)` failure and keep the long Rust analysis off pull requests.

The failing autobuild ran Gradle 8.11.1 on the runner's default JDK 25 and exited with `Unsupported class file major version 69`. Pin the Gradle daemon JVM to JDK 17 (already required by the Android client) and replace default setup with an advanced workflow: Actions, C/C++, Python and Java/Kotlin run on pull requests and `main` pushes, while Rust runs weekly and on manual dispatch.

Java/Kotlin uses an explicit Gradle `assemble` build on JDK 17, so CodeQL traces both Android composite builds without relying on autobuild detection. Rust keeps `build-mode: none`; only its schedule changes.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":".\\gradlew.bat --no-daemon assemble","environment":"JDK 17, Android SDK 35, Gradle 8.11.1, ab929064","result":"PASS","source":"self-reported","artifact":"none","reason":"BUILD SUCCESSFUL in 1m 24s; both Android composite builds compiled."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":".\\gradlew.bat --no-daemon testClasses","environment":"JDK 17, Android SDK 35, Gradle 8.11.1, ab929064","result":"PASS","source":"self-reported","artifact":"none","reason":"BUILD SUCCESSFUL in 41s."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"gradle --no-daemon -q printJvm with gradle/gradle-daemon-jvm.properties toolchainVersion=17","environment":"Gradle 8.11.1 launched on JDK 22","result":"PASS","source":"self-reported","artifact":"none","reason":"Printed JVM=17.0.12; daemon criteria also applies with --no-daemon."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"CodeQL advanced workflow on the pull request","environment":"GitHub Actions, ubuntu-latest","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Workflow is added by this change and has not run yet."}
  ],
  "limitations": ["The advanced workflow has not executed on GitHub yet.", "Default setup must be disabled after this workflow reaches the default branch, otherwise both configurations compete.", "The weekly Rust schedule cannot be observed until it is merged."]
}
```
