# Public profile appearance and banner authorization

Authenticated GET /users/{id}/profile returns public appearance, avatar, optional visible banner, biography and status text. It keeps the existing block boundary and excludes private presence preferences. Existing GET /users/{id} and search remain unchanged.

PATCH /users/me accepts nullable pill_style (0–2), pill_secondary_color (#RRGGBB), and an owned completed banner_upload_id. Banner images reuse the PNG/JPEG profile-image validation policy. Hidden banners (solid/gradient mode) are not exposed to peers. Referenced banners cannot be deleted until detached. Migration 20261012_0014 adds two nullable columns and does not change existing user values.

Two Linux runs passed 16 integration tests, including full appearance, private-field omission, block checks, unready/foreign upload rejection, hidden-banner authorization and delete-in-use. Ruff passed after formatting. Initial local Docker dependencies were unavailable; owned Linux fixture setup failures (IPAM None and exhausted 172.30 space) are retained and corrected with a checked non-overlapping subnet. Only the owned private test database/Redis were truncated by pytest; production was not touched by these tests.

Windows HTTP integration tests and production deployment are not yet covered by this report. The Windows entry is the failed fixture attempt, not Windows backend acceptance. Backend changes are isolated in this owner worktree; client contract requests are recorded separately.

## Recorded task timings

Window (first/last recorded commands, not the whole task): 4895.323s; measured command coverage: 127.995s; outside measurements: 4767.327s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| backend-regressions-final | 31.968 | PASS |
| backend-regressions | 31.467 | PASS |
| backend-image | 24.914 | PASS |
| backend-openapi | 12.683 | PASS |
| backend-regressions-initial | 8.859 | FAIL |
| backend-migration | 6.274 | PASS |
| backend-fixture-network | 3.420 | PASS |
| backend-bucket | 2.969 | PASS |
| backend-image-recheck | 1.817 | PASS |
| backend-image-cached | 1.466 | PASS |
| backend-lint-final | 1.427 | PASS |
| backend-fixture-fixed | 0.415 | FAIL |
| backend-fixture | 0.315 | FAIL |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"python\", \"-c\", \"import os,time;from minio import Minio;m=Minio(os.environ[\\\"ORBITCHAT_MINIO_ENDPOINT\\\"],access_key=os.environ[\\\"ORBITCHAT_MINIO_ACCESS_KEY\\\"],secret_key=os.environ[\\\"ORBITCHAT_MINIO_SECRET_KEY\\\"],secure=False);m.make_bucket(\\\"orbitchat\\\") if not m.bucket_exists(\\\"orbitchat\\\") else None\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-bucket.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/setup-backend-test.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-fixture-fixed.json",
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
      "artifact": "docs\\verification\\public-profile-evidence\\backend-fixture-network.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"python3\", \"/home/scr/flint-social-media-20261012/setup-backend-test.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-fixture.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-image-cached.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-image-recheck.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"build\", \"-t\", \"flint-social-backend-test:0.2.10\", \"-f\", \"/home/scr/flint-social-media-20261012/backend-source/server/Dockerfile.test\", \"/home/scr/flint-social-media-20261012/backend-source/server\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"flint-social-backend-test:0.2.10\", \"ruff\", \"check\", \"--no-cache\", \"src/orbitchat/users\", \"src/orbitchat/api/users.py\", \"src/orbitchat/db/models.py\", \"src/orbitchat/uploads/service.py\", \"migrations/versions/20261012_0014_profile_appearance.py\", \"tests/integration/test_public_profiles.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-lint-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"flint-social-backend-test:0.2.10\", \"alembic\", \"upgrade\", \"head\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-migration.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--label\", \"orbitchat.task=social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/output:/result\", \"flint-social-backend-test:0.2.10\", \"python\", \"scripts/export_openapi.py\", \"--output\", \"/result/openapi.yaml\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-openapi.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"flint-social-media-20261012\", \"--env-file\", \"/home/scr/flint-social-media-20261012/test.env\", \"-v\", \"/home/scr/flint-social-media-20261012/backend-source/server:/work:ro\", \"-w\", \"/work\", \"-e\", \"PYTHONPATH=/work/src\", \"flint-social-backend-test:0.2.10\", \"pytest\", \"-q\", \"tests/integration/test_public_profiles.py\", \"tests/integration/test_users_api.py\", \"tests/integration/test_relationships_api.py\", \"tests/integration/test_uploads_api.py::test_avatar_assignment_access_replacement_and_profile_events\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-regressions-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"compose\", \"-p\", \"flint-social-test-20261012\", \"-f\", \"compose.test.yaml\", \"--profile\", \"test\", \"run\", \"--build\", \"--rm\", \"backend-test\", \"pytest\", \"-q\", \"tests/integration/test_public_profiles.py\", \"tests/integration/test_users_api.py\", \"tests/integration/test_relationships_api.py\", \"tests/integration/test_uploads_api.py::test_avatar_assignment_access_replacement_and_profile_events\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs\\verification\\public-profile-evidence\\backend-regressions-initial.json",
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
      "artifact": "docs\\verification\\public-profile-evidence\\backend-regressions.json"
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication."
  ]
}
```
