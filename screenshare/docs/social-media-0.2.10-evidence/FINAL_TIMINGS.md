# Recorded task timings

Window (explicit task boundaries): 8367.014s; measured command coverage: 1733.553s; outside measurements: 6633.461s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| linux-release | 379.805 | PASS |
| windows-release-fixed | 288.703 | PASS |
| linux-client-regressions-sdk | 188.579 | PASS |
| linux-client-regressions | 175.556 | FAIL |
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
| backend-regressions-final | 31.968 | PASS |
| backend-regressions | 31.467 | PASS |
| backend-health-regressions | 27.856 | FAIL |
| profile-swatch-actual-ui | 25.313 | FAIL |
| backend-image | 24.914 | PASS |
| backend-health-full-fixture | 22.950 | PASS |
| client-check-models-fixed | 21.750 | PASS |
| backend-production-build | 20.856 | PASS |
| client-check-ui-fixed | 20.281 | FAIL |
| backend-health-image | 18.598 | PASS |
| android-gradle-fixed | 15.312 | FAIL |
| library-profile-codecs | 14.938 | PASS |
| linux-package | 14.630 | PASS |
| backend-deployment-recovered | 14.436 | PASS |
| native-activate | 13.083 | PASS |
| linux-bridge-package | 12.986 | PASS |
| backend-openapi | 12.683 | PASS |
| backend-regressions-initial | 8.859 | FAIL |
| backend-migration | 6.274 | PASS |
| native-publication-dry-run | 5.623 | PASS |
| native-metadata-sign | 4.765 | PASS |
| public-release-readback | 3.953 | PASS |
| profile-image-regressions | 3.829 | PASS |
| backend-fixture-network | 3.420 | PASS |
| backend-bucket | 2.969 | PASS |
| linux-stage | 2.668 | PASS |
| android-sign | 1.953 | PASS |
| backend-image-recheck | 1.817 | PASS |
| extras-activate | 1.467 | PASS |
| backend-image-cached | 1.466 | PASS |
| backend-lint-final | 1.427 | PASS |
| android-activate | 1.366 | PASS |
| fixture-stop | 1.317 | PASS |
| android-gradle | 0.797 | FAIL |
| backend-fixture-fixed | 0.415 | FAIL |
| backend-fixture | 0.315 | FAIL |
| windows-release | 0.032 | FAIL |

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
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"python\", \"-c\", \"import os,time;from minio import Minio;m=Minio(os.environ[\\\"ORBITCHAT_MINIO_ENDPOINT\\\"],access_key=os.environ[\\\"ORBITCHAT_MINIO_ACCESS_KEY\\\"],secret_key=os.environ[\\\"ORBITCHAT_MINIO_SECRET_KEY\\\"],secure=False);m.make_bucket(\\\"orbitchat\\\") if not m.bucket_exists(\\\"orbitchat\\\") else None\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-bucket.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/recover-backend-health.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-deployment-recovered.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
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
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/setup-backend-test.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-fixture-network.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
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
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/unit/test_foundation_faults.py\", \"tests/unit/test_upload_no_scanner.py\", \"tests/integration/test_foundation.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-health-full-fixture.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"build\", \"-t\", \"orbitchat-api:flint-0.2.10-profiles-health\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-production/server/Dockerfile\", \"/home/scr/flint-social-media-20261012/backend-production/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-health-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/unit/test_foundation_faults.py\", \"tests/unit/test_upload_no_scanner.py\", \"tests/integration/test_foundation.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-health-regressions.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-image-cached.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-image-recheck.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"flint-social-backend-test:0.2.10\", \"ruff\", \"check\", \"--no-cache\", \"src/orbitchat/users\", \"src/orbitchat/api/users.py\", \"src/orbitchat/db/models.py\", \"src/orbitchat/uploads/service.py\", \"migrations/versions/20261012_0014_profile_appearance.py\", \"tests/integration/test_public_profiles.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-lint-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"alembic\", \"upgrade\", \"head\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-migration.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/output:/result\", \"flint-social-backend-test:0.2.10\", \"python\", \"scripts/export_openapi.py\", \"--output\", \"/result/openapi.yaml\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-openapi.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"build\", \"-t\", \"orbitchat-api:flint-0.2.10-profiles\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-production/server/Dockerfile\", \"/home/scr/flint-social-media-20261012/backend-production/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-production-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/integration/test_public_profiles.py\", \"tests/integration/test_users_api.py\", \"tests/integration/test_relationships_api.py\", \"tests/integration/test_uploads_api.py::test_avatar_assignment_access_replacement_and_profile_events\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\orbi chat\\.codex\\worktrees\\client-social-media\\screenshare\\docs\\social-media-0.2.10-evidence\\backend-regressions-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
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
      "area": "client",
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
      "reason": "Process exited 101; retained, including failures preceding fixes."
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
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication."
  ]
}
```
