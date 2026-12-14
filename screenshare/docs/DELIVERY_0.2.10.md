# Flint 0.2.10 delivered

Published native and Android feeds select 0.2.10 (Android 20210). Server and independent public HTTPS reads match all 13 files; previous 0.2.9 payloads are retained. The production API runs the guarded profile endpoint and migration 20261012_0014; public readiness is ready. Only the API container changed; unrelated container identities were checked. Four owned test services were stopped after verification.

PR #173 (profile API), #175 (readiness revision fix) and #174 (client) merged into integration. Client release source: 938415051203c61418eefb916ea90b86dfba5ccf; backend production source: f3e0b3701ba62073437d685887d3920e7d5823cb. Linux source archive contained identical runtime code before the evidence-only commit. Production builds exclude synthetic-media-tests.

Evidence: Windows 70 client tests + profile PNG test passed; Linux scoped social/profile/media tests passed; Android ARM64 native and Java/Kotlin APK builds passed; signatures retained and verified. Backend profile access/ownership/block tests: 16 passed. Readiness/scanner/foundation checks after adding the missing owned LiveKit dependency: 23 passed. All intermediate failures below remain visible.

Download page: https://ghostdrive.zapto.org/native/downloads/0.2.10/

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/android/publish-android.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-activate.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"powershell.exe\", \"-NoProfile\", \"-Command\", \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\android-gradle-fixed.json",
      "reason": "SDK environment absent in the new worktree; set explicit ANDROID_HOME and APK built successfully."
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
      "reason": "Nested shell environment quoting and missing wrapper path; replaced with cached Gradle launcher."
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
      "reason": "FFplay emitted terminal stats escape bytes; -nostats added and all four audio tests passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"python\", \"-c\", \"import os,time;from minio import Minio;m=Minio(os.environ[\\\"ORBITCHAT_MINIO_ENDPOINT\\\"],access_key=os.environ[\\\"ORBITCHAT_MINIO_ACCESS_KEY\\\"],secret_key=os.environ[\\\"ORBITCHAT_MINIO_SECRET_KEY\\\"],secure=False);m.make_bucket(\\\"orbitchat\\\") if not m.bucket_exists(\\\"orbitchat\\\") else None\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-bucket.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/recover-backend-health.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-deployment-recovered.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/setup-backend-test.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-fixture-fixed.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/setup-backend-test.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-fixture-network.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/setup-backend-test.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-fixture.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/unit/test_foundation_faults.py\", \"tests/unit/test_upload_no_scanner.py\", \"tests/integration/test_foundation.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-health-full-fixture.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"orbitchat-api:flint-0.2.10-profiles-health\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-production/server/Dockerfile\", \"/home/scr/flint-social-media-20261012/backend-production/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-health-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/unit/test_foundation_faults.py\", \"tests/unit/test_upload_no_scanner.py\", \"tests/integration/test_foundation.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-health-regressions.json",
      "reason": "Profile-only test fixture had no LiveKit service; owned dependency added and all 23 tests passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-image-cached.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-image-recheck.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"flint-social-backend-test:0.2.10\", \"ruff\", \"check\", \"--no-cache\", \"src/orbitchat/users\", \"src/orbitchat/api/users.py\", \"src/orbitchat/db/models.py\", \"src/orbitchat/uploads/service.py\", \"migrations/versions/20261012_0014_profile_appearance.py\", \"tests/integration/test_public_profiles.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-lint-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"alembic\", \"upgrade\", \"head\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-migration.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/output:/result\", \"flint-social-backend-test:0.2.10\", \"python\", \"scripts/export_openapi.py\", \"--output\", \"/result/openapi.yaml\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-openapi.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"orbitchat-api:flint-0.2.10-profiles\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-production/server/Dockerfile\", \"/home/scr/flint-social-media-20261012/backend-production/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-production-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/integration/test_public_profiles.py\", \"tests/integration/test_users_api.py\", \"tests/integration/test_relationships_api.py\", \"tests/integration/test_uploads_api.py::test_avatar_assignment_access_replacement_and_profile_events\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-regressions-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"compose\", \"-p\", \"flint-social-test-20261012\", \"-f\", \"compose.test.yaml\", \"--profile\", \"test\", \"run\", \"--build\", \"--rm\", \"backend-test\", \"pytest\", \"-q\", \"tests/integration/test_public_profiles.py\", \"tests/integration/test_users_api.py\", \"tests/integration/test_relationships_api.py\", \"tests/integration/test_uploads_api.py::test_avatar_assignment_access_replacement_and_profile_events\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-regressions-initial.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/integration/test_public_profiles.py\", \"tests/integration/test_users_api.py\", \"tests/integration/test_relationships_api.py\", \"tests/integration/test_uploads_api.py::test_avatar_assignment_access_replacement_and_profile_events\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-regressions.json"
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
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/protected-publish.py\", \"extras\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\extras-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/stop-fixture.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\fixture-stop.json"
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
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.10/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.10/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\linux-bridge-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"social_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\linux-client-regressions-sdk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"social_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\linux-client-regressions.json",
      "reason": "Native WebRTC artifact was not cached for the new normal profile; controlled builder allowed network and regression/build passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.10/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.10/arch-package\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.10/arch-runtime\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/protected-publish.py\", \"activate\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\native-activate.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/client-social-media/sign-manifest.ps1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\native-metadata-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/protected-publish.py\", \"dry-run\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\native-publication-dry-run.json"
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
      "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/client-social-media/readback.py\", \"public\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\public-release-readback.json"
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
      "reason": "CLI option order treated --release as executable; corrected command built the signed release."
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
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/deploy-backend.py\"]",
      "environment": "Owned Linux server process",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\social-media-0.2.10-evidence\\backend-deployment-process.json",
      "reason": "Original readiness mismatch 0013/0014; failed receipt retained separately from the successful deployment report."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/readback.py\", \"server\"]",
      "environment": "Owned Linux server process",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\social-media-0.2.10-evidence\\server-readback-process.json"
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication.",
    "Physical microphone/speaker latency, a new cross-OS audio call and a physical installed-client UI pass were NOT RUN. Synthetic PCM, decoded media, rendered UI and platform compilation are separate evidence.",
    "Normal preview bounds: automatic photos <=32 MiB, other automatic media <=8 MiB; explicit downloads have no application file-size ceiling.",
    "Hosted CI did not run because the GitHub Actions budget prevents execution; local results are not CI passes.",
    "The initial backend deployment had degraded readiness until the expected migration revision was corrected. Existing columns/data were preserved; only API/migration changed.",
    "The test-source formatting changes do not change server behavior. Historical release artifacts and unrelated worktrees remain retained."
  ]
}
```
