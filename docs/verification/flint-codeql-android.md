## Summary

Fix [CodeQL Java/Kotlin autobuild](https://github.com/socir9/Flint/actions/runs/49525692866/job/152476520030) on abcdb252. The default scanner starts at the repository root and could not discover either nested Android build. Expose both through a Gradle composite with the existing Gradle 8.11.1 version, a checksum-pinned wrapper and root clean, assemble and testClasses tasks. Pass the in-process Kotlin compiler setting to both included builds so tracing sees Kotlin even with a warm daemon.

Standalone Android builds, signing, desktop Slint sources and the default GitHub scanning configuration remain unchanged.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"codeql database create ../db-before --language=java-kotlin --build-mode=autobuild --source-root=. --threads=3","environment":"CodeQL CLI 2.27.7, JDK 17, abcdb252","result":"FAIL","source":"self-reported","artifact":"E:/Temp/flint-codeql-abcdb252/ql-before.log","reason":"Original checkout exited 2 with the same missing build command as GitHub."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"codeql database create ../db-after3 --language=java-kotlin --build-mode=autobuild --source-root=. --threads=3","environment":"CodeQL CLI 2.27.7, JDK 17, Android SDK 35, Gradle 8.11.1","result":"PASS","source":"self-reported","artifact":"E:/Temp/flint-codeql-abcdb252/ql-after3.log"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"CodeQL default setup, Analyze (java-kotlin)","environment":"GitHub Actions","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Hosted run pending at submission."}
  ],
  "limitations": ["One intermediate local run lacked the XML extractor. A second created a database containing only Java. The final source archive includes all 54 tracked Java/Kotlin files under app/src/main and 27 under app/src/test across both builds. Instrumentation tests are outside the root testClasses task. Database creation does not run the query suite. No release or deployment."]
}
```
