# Native task performance: measured causes and repairs

## Measured results

| Measurement | Before / optimized | Evidence |
| --- | --- | --- |
| Same Linux helper regression, forced helper rebuild | release 31.919s / normal test 2.970s (10.75x faster) | helper-release-controlled.json; helper-dev-controlled.json |
| Unchanged helper after resource-path repair | 0.415s; Cargo performed no compilation | helper-dev-fresh.json; final-linux-output.log.gz |
| Windows unchanged helper check | before 1.281s with unnecessary compilation / after 0.781s without compilation | windows-fingerprint-before.log.gz; windows-fingerprint-after.log.gz |
| Generate previous full task timing report | 0.125s | automatic-retrospective.json |
| Workflow regression suites | 8 Windows + 8 Linux tests passed | workflow-windows-freshness.json; workflow-linux-final.json |

The 590.955s Linux profiling run rebuilt only four workspace packages, with dependencies cached. Cargo's report attributes 571.92s to the final `screenshare` executable, 121.70s to the updater executable (overlapping), 13.71s to the screenshare library, and 3.29s to Slint's build-script execution. Binary time includes compilation/optimization/linking; this stable Cargo report does not split that binary duration into individual LTO/linker phases. During the run the final screenshare rustc used opt-level=3 and thin LTO; the container used its four-CPU quota (~400% CPU), about 2.5 GiB of a 6 GiB limit. These sampled readings are observational, not a CPU-allocation benchmark.

The previous 2h20m task's receipts cover only 1466.955 seconds of elapsed time. Most elapsed time was outside measured commands, so compiler tuning alone cannot fix that workflow. `audio-retrospective.json` preserves the reconstructed totals; unmeasured time is not automatically idle time.

## Concrete defects fixed

1. The helper build script emitted workspace-relative `file!()` as member-relative `rerun-if-changed`. Cargo looked for `update-helper/update-helper/../packaging/windows-version-resource.rs`, which does not exist, and marked every build dirty. Both callers now resolve the real shared source from CARGO_MANIFEST_DIR. A real Cargo regression proves unchanged source is fresh and a real shared-source change still rebuilds.
2. The local wrapper required Node.js, absent from the Arch builder. The replacement writes local-process receipts directly in Python; hosted CI retains its separate machine-evidence authority. The original failure is preserved.
3. Direct `cargo test --release`, `-r`, toolchain-prefixed and custom-profile forms bypassed the old wrapper's guard. Normal tests now use dev/test profiles; optimization-specific tests require an explicit reason. Production thin LTO is unchanged.
4. Reporting was recreated manually. One reusable report generator now preserves failures, validates exit-status consistency, computes interval unions, identifies slow steps and produces the required Test Evidence block. Missing platform checks remain NOT RUN.

The runner also preserves original receipts, acquires a cross-process Cargo-cache lease, reports progress every 30s, separates lock wait from child execution, saves Cargo timing HTML and records Linux cgroup CPU limits/throttling when available. The counters cover the whole cgroup. It never deletes caches or skips tests based on timestamps. Existing Cargo content/fingerprint behavior still controls compilation.

The repository agent guide now requires scoped checks, reuse of these tools, stable cache/flags, batching independent work, concrete early measurements, and one code/evidence PR when practical. Platform release scope follows the requested/affected platform. These are workflow changes, not a guarantee that every future task finishes within a fixed duration.

Cargo timing references: https://doc.rust-lang.org/cargo/reference/timings.html and https://doc.rust-lang.org/cargo/commands/cargo-build.html . HTML is retained rather than treated as a stable machine API.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"screenshare/scripts/task-report.py\", \"report\", \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/evidence\", \"--started-at\", \"2026-10-12T13:45:53.108Z\", \"--finished-at\", \"2026-10-12T16:06:30.849Z\", \"--output\", \"I:/orbi chat/.codex/native-task-performance/audio-retrospective.md\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\automatic-retrospective.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-dev-cold.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-dev-controlled.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-dev-fresh.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-dev-rebuild.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--release\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-release-controlled.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--release\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-release-rebuild.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--release\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\helper-release-repair.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\linux-release-profile.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"-v\", \"/home/scr/flint-task-performance-20261012/source:/source\", \"-w\", \"/source\", \"flint-release:0.2.5\", \"python\", \"screenshare/scripts/headless-checks.py\", \"--target-dir\", \"/tmp/tool-cache\", \"--evidence-dir\", \"evidence\", \"old-probe\", \"--\", \"python\", \"-c\", \"print(1)\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\old-runner-node-missing.json",
      "reason": "Controlled baseline: existing wrapper cannot start a command in the Arch builder because Node.js is absent. The Python-only replacement and both OS regression suites passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--manifest-path\", \"I:/orbi chat/.codex/native-task-performance/timing-fixture/Cargo.toml\", \"--lib\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\timing-html-windows.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\windows-fingerprint-after.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\windows-fingerprint-before.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\windows-fingerprint-repair-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\windows-helper-profile-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\windows-helper-warm-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_task_workflow.py\", \"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-linux-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_task_workflow.py\", \"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-linux.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_task_workflow.py\", \"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-windows-cpu.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_task_workflow.py\", \"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-windows-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_task_workflow.py\", \"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-windows-freshness.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_task_workflow.py\", \"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-windows-python.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"-m\",\"unittest\",\"discover\",\"-s\",\"screenshare/scripts\",\"-p\",\"test_task_workflow.py\",\"-v\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\task-performance-evidence\\workflow-windows.json"
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication.",
    "The Linux full-release profiling build used integration 0dddfb1, before these tooling changes. It was not published.",
    "The controlled comparison runs the same real Linux updater regression, with compatible dependencies already present and a timestamp touch of only the owned helper source to force rebuilding; shipped release/LTO flags stay unchanged.",
    "Cold preparation of the new normal-profile cache is separately retained; warm ratios do not describe cold builds.",
    "A resource-path formatting-only edit followed the final Linux tests; no logic changed.",
    "Windows/Linux physical GUI/device acceptance and a new application release were NOT RUN: build/workflow-only task.",
    "Initial direct SFTP into builder-owned source files was denied; files were then staged under the SSH account and copied into this owned test source.",
    "Hosted CI is separate from these local results; the repository has an observed Actions budget block."
  ]
}
```
