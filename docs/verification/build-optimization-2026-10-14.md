# Build optimization evidence retained on 2026-10-14

The changes in [Android #190](https://github.com/socir9/OrbitChat/pull/190),
[Windows #191](https://github.com/socir9/OrbitChat/pull/191),
[Linux #192](https://github.com/socir9/OrbitChat/pull/192),
[backend #193](https://github.com/socir9/OrbitChat/pull/193), and
[Android publication safety #194](https://github.com/socir9/OrbitChat/pull/194)
are merged into `integration`. Their PR descriptions already retain commands,
local test claims, initial failures, corrections, and execution limitations.
This report adds the safe details of a previously ignored Android verification
receipt. It does not repeat those test suites or claim a new release.

## Source synchronization

At integration commit `fa1e5d8c113d6d2308b0c910d17156345aeb5dd1`, all 18
files below had identical local and `origin/integration` Git blob IDs, using
`git hash-object <path>` and `git rev-parse origin/integration:<path>`.
Line-ending normalization follows the repository Git attributes.

| Scope | Files already retained in Git |
| --- | --- |
| Android | `screenshare/android/README.md`; `screenshare/android/scripts/build-native.ps1`; `publish-android.py`; `release-android-lib.ps1`; `release-android.ps1`; `release-policy.json`; `test-release-android.ps1`; `test_publish_android.py` (scripts in the same directory) |
| Windows/shared runner | `docs/BUILD_WORKFLOWS.md`; `screenshare/scripts/headless-checks.py`; `screenshare/scripts/test_task_workflow.py` |
| Linux | `screenshare/scripts/package-arch.py`; `screenshare/scripts/test_package_arch.py`; Linux guidance in the shared build-workflows document |
| Backend | `infra/docker/README.md`; `server/.dockerignore`; `server/Dockerfile`; `server/Dockerfile.test`; `server/tests/unit/test_build_cache.py` |

No missing test or release script was found in this comparison.

## Historical Android receipt

The source was the existing, ignored `verify-existing/report.json` produced
by `release-android.ps1 -Version 0.2.23 -Mode VerifyOnly -ApkPath <existing-apk>`.
Host usernames, absolute paths, SDK/cache locations, server addresses, and
signing configuration are omitted. APKs and the raw receipt remain local.

| Field | Retained value |
| --- | --- |
| Original receipt SHA-256 | `4504f673ee094a611e475951769871937d924ecb9ef857cc84ec609b78b3ea57` |
| Recorded source commit | `6e922008589deda3c8d8dbf97d18ec378219cdf6` |
| Recorded source state | Dirty checkout; this SHA alone does not identify every tested script edit |
| APK version / version code | `0.2.23` / `20223` |
| Recorded APK SHA-256 | `96339daa4e2e9e32cfb95a321f4ecf124866d1580f8785f4c6bb05f8f6afebb0` |
| JNI limitation | Standalone APK verification; no producer JNI chain available |

| Attempt (UTC) | Recorded overall status | Total seconds | Preflight seconds | Verification seconds |
| --- | --- | --- | --- | --- |
| 2026-10-14 18:30:00.9346891 to 18:30:02.7560179 | PASS in the historical receipt | 2.390 | 0.573 | 0.415 |
| 2026-10-14 18:30:40.6517621 to 18:30:41.3735227 | PASS in the historical receipt | 1.332 | 0.613 | 0.417 |

Both attempts recorded Rust, Gradle, signing, publication, and HTTPS readback
as SKIPPED: VerifyOnly reused an existing artifact, and no publication was
requested. The receipt contains no process exit code or hosted CI identity.
Its recorded PASS fields are historical local claims, not independently
authenticated process results or a current rerun. The recorded total timing
and timestamp interval are preserved as recorded; they are not interchangeable
measurements. No Android 0.2.24 build or end-to-end speed claim follows from them.

## Hosted CI limitation

The original PR check rollups contain failed Actions checks and successful
GitGuardian checks; they must not be described as an all-green CI run.
For example, [PR #194 evidence-format](https://github.com/socir9/OrbitChat/actions/runs/38618046417/job/116038094575)
has an annotation stating that an Actions budget prevented the job from starting.
This is blocked execution, not evidence that the test suite passed or ran.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "infrastructure",
      "command": "git hash-object <path>; git rev-parse origin/integration:<path> for the 18 files listed above; gh pr list --repo socir9/OrbitChat --state all --limit 300 --json number,title,state,headRefName,baseRefName,url,mergedAt,mergeCommit",
      "environment": "Local Windows checkout, Git, authenticated GitHub CLI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/build-optimization-2026-10-14.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "git diff --cached --check",
      "environment": "Existing clean worktree; documentation-only change",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/build-optimization-2026-10-14.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "No Linux test rerun",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Existing PR #192, #193 and #194 Test Evidence",
      "reason": "Retaining an existing receipt and confirming source synchronization does not require another build or test suite."
    }
  ],
  "limitations": [
    "Historical receipt status is not process-exit or hosted-CI attestation.",
    "No new Android, Windows or Linux build, backend suite, production change or publication.",
    "The original dirty source state and missing JNI producer chain limit historical attribution."
  ]
}
```
