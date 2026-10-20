# Recorded task timings

Window (explicit task boundaries): 3685.183s; measured command coverage: 2861.853s; outside measurements: 823.330s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| c-final-workspace | 576.941 | FAIL |
| c-regressions-first | 414.400 | FAIL |
| c-clippy | 208.299 | FAIL |
| c-mobile-preview | 203.682 | PASS |
| c-mobile-adapter | 183.695 | FAIL |
| c-mobile-green | 178.599 | PASS |
| c-viewport-cards | 152.372 | PASS |
| c-clippy-final | 148.468 | PASS |
| c-viewport-idle-fix | 140.143 | PASS |
| c-red-online | 131.448 | FAIL |
| c-viewport-second | 114.285 | PASS |
| c-observer-suites-green | 107.912 | PASS |
| c-clippy-media-final | 84.860 | PASS |
| c-benchmark-after | 59.989 | PASS |
| c-final-clippy | 51.231 | PASS |
| c-memory-red-baseline | 50.583 | FAIL |
| c-viewport-geometry | 46.009 | FAIL |
| c-final-mobile | 43.503 | FAIL |
| c-lifecycle-observer | 41.901 | PASS |
| c-final-benchmark | 39.756 | PASS |
| c-benchmark-before | 35.591 | PASS |
| c-mobile-fallback-green2 | 31.169 | PASS |
| c-app-first | 23.665 | FAIL |
| c-viewport-first | 20.047 | FAIL |
| c-final-memory | 17.384 | PASS |
| c-green-first | 15.170 | PASS |
| c-mobile-fallback-green | 13.863 | FAIL |
| c-test-user-image | 7.146 | PASS |
| c-fmt-workspace | 3.500 | FAIL |
| c-fmt-full-baseline | 2.078 | FAIL |
| c-red | 1.219 | FAIL |
| c-fmt-base | 0.310 | FAIL |
| c-format-hunks-final | 0.217 | PASS |
| c-format-check-final | 0.208 | PASS |
| c-format-hunks-host | 0.165 | PASS |
| c-format-changed | 0.116 | PASS |
| c-format-confirmed | 0.115 | PASS |
| c-pr-structure | 0.114 | PASS |
| c-pr-ci-structure | 0.064 | PASS |
| c-format-hunks | 0.033 | FAIL |
| c-format-new-final | 0.032 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-app-first.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-benchmark-after.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-benchmark-before.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-clippy-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-clippy-media-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-clippy.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_measure\", \"--features\", \"synthetic-media-tests\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-benchmark.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-clippy.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_memory_probe\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-memory.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-mobile.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-final-workspace.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"work/stage-c/format-base/media.rs\", \"work/stage-c/format-base/media_types.rs\", \"work/stage-c/format-base/process.rs\", \"work/stage-c/format-base/chat.rs\", \"work/stage-c/format-base/login.rs\", \"work/stage-c/format-base/sound_settings.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-fmt-base.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"work/stage-c/baseline/screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-fmt-full-baseline.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-fmt-workspace.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/media.rs\", \"screenshare/src/media_types.rs\", \"screenshare/src/process.rs\", \"screenshare/src/media_loader.rs\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_tests.rs\", \"screenshare/src/thumbnail_ui.rs\", \"screenshare/src/sound_settings.rs\", \"screenshare/android/src/mobile_media.rs\", \"screenshare/android/src/native.rs\", \"screenshare/tests/thumbnail_measure.rs\", \"screenshare/tests/thumbnail_viewport.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_viewport.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-changed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/media.rs\", \"screenshare/src/media_loader.rs\", \"screenshare/src/media_memory_tests.rs\", \"screenshare/src/media_types.rs\", \"screenshare/src/process.rs\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_tests.rs\", \"screenshare/src/thumbnail_ui.rs\", \"screenshare/src/sound_settings.rs\", \"screenshare/android/src/mobile_media.rs\", \"screenshare/android/src/native.rs\", \"screenshare/tests/thumbnail_measure.rs\", \"screenshare/tests/thumbnail_viewport.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_adapter.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/media.rs\", \"screenshare/src/media_loader.rs\", \"screenshare/src/media_memory_tests.rs\", \"screenshare/src/media_types.rs\", \"screenshare/src/process.rs\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_tests.rs\", \"screenshare/src/thumbnail_ui.rs\", \"screenshare/src/sound_settings.rs\", \"screenshare/android/src/mobile_media.rs\", \"screenshare/android/src/native.rs\", \"screenshare/tests/thumbnail_measure.rs\", \"screenshare/tests/thumbnail_viewport.rs\", \"screenshare/tests/support/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_viewport.rs\", \"screenshare/android/preview/tests/thumbnail_adapter.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-confirmed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-c/format-hunks.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-hunks-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-c/format-hunks.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-hunks-host.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-c/format-hunks.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-hunks.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/thumbnail.rs\", \"screenshare/src/thumbnail_ui.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-format-new-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"stage_c\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-green-first.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_blocked_metadata_switch_and_shutdown_reap_children\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-lifecycle-observer.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"work/stage-c/baseline/screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"stage_c_memory_probe\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-memory-red-baseline.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-adapter.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"thumbnail_adapter\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-fallback-green.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"thumbnail_adapter\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-fallback-green2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-mobile-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--test\", \"emoji-rendering\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-observer-suites-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"work/stage-c/pr-event.json\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-pr-ci-structure.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\", \".github/scripts/test-evidence.mjs\", \"validate\", \"work/stage-c/pr-event.json\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-pr-structure.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"stage_c\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-red-online.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"stage_c\", \"--\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-red.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--features\", \"synthetic-media-tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-regressions-first.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"--host=unix:///var/run/docker.sock\", \"build\", \"-t\", \"orbitchat-cloud-native:stage-c\", \"work/stage-c/image\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-test-user-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-cards.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-first.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-geometry.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-idle-fix.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"thumbnail_viewport\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-c/raw-check-artifacts.zip — c-viewport-second.json"
    },
    {
      "platform": "Windows",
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
