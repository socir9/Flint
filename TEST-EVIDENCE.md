# Final result and coverage

Built Flint 0.2.25-16 for Arch from integration `04217035cf6418a23f8af6999e6ab2d2c6232f84` plus this update.

- Final login restart/logout/unchecked-Remember-me UI test: PASS.
- Multiple-file drop callback and draft ownership tests: PASS (20 focused chat tests, followed by the final callback check).
- Encrypted session lifecycle, tamper rejection and logout marker tests: PASS within the 37-test library run.
- Final settings speed/click interaction and actual login/chat layout tests: PASS.
- Optimized client/helper build, runtime staging and Arch packaging: PASS.
- Packaged client/helper bytes match the freshly built release binaries: PASS.
- Server and Android-specific files match upstream Git blob hashes.

Earlier failures are retained below: the first compile exposed an API type mismatch
that was fixed; UI runs exposed stale scrolling expectations/hit coordinates in
the tests, which were corrected and passed. The broad binary test run had 73
passing tests and eight existing backend fixture tests blocked by localhost socket
creation (`Operation not permitted`); their network assertions could not run here.
The API refresh/revocation test now uses the production local store on Linux, but
its localhost fixture was not run in this restricted workspace. No live server,
file-manager drag, camera/microphone/screen, or installed-package GUI session was
accessed. Windows and Android builds were not requested or run. No release was
published and no server deployment was performed.

# Recorded task timings

Window (explicit task boundaries): 1362.843s; measured command coverage: 676.711s; outside measurements: 686.132s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| release | 324.259 | PASS |
| ui-session | 82.180 | FAIL |
| regression | 81.009 | FAIL |
| final-ui | 53.122 | FAIL |
| final-ui-corrected | 41.305 | PASS |
| drop-callbacks | 34.483 | PASS |
| final-drop | 33.473 | PASS |
| check | 17.550 | FAIL |
| package | 7.398 | PASS |
| stage | 1.366 | PASS |
| verify-package | 0.565 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bin\", \"screenshare\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/check.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"chat::tests::\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/drop-callbacks.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"chat::tests::file_drop_callback\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/final-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"settings_scroll\", \"--test\", \"ui_layout\", \"--test\", \"remember_me\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/final-ui-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"settings_scroll\", \"--test\", \"ui_layout\", \"--test\", \"remember_me\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/final-ui.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/dist/local-session-drop/runtime\", \"--output\", \"screenshare/dist/local-session-drop/package\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bin\", \"screenshare\", \"--\", \"--skip\", \"network::api\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/regression.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--offline\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"-p\", \"orbitchat-update\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"../OrbitChat-integration/screenshare/target/release/screenshare\", \"--helper\", \"../OrbitChat-integration/screenshare/target/release/orbitchat-update\", \"--output\", \"screenshare/dist/local-session-drop/runtime\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"remember_me\", \"--test\", \"settings_scroll\", \"--test\", \"gui_zip_ui\", \"--test\", \"chat-history-scroll\", \"--test\", \"ui_layout\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/ui-session.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"-c\", \"set -euo pipefail; tar --zstd -xOf screenshare/dist/local-session-drop/package/flint-chat-0.2.25-16-x86_64.pkg.tar.zst usr/bin/flint | cmp - ../OrbitChat-integration/screenshare/target/release/screenshare; tar --zstd -xOf screenshare/dist/local-session-drop/package/flint-chat-0.2.25-16-x86_64.pkg.tar.zst usr/bin/flint-update | cmp - ../OrbitChat-integration/screenshare/target/release/orbitchat-update\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/local-session-drop-evidence/verify-package.json"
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
