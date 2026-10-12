# Recorded task timings

Window (first/last recorded commands, not the whole task): 1036.175s; measured command coverage: 782.719s; outside measurements: 253.456s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| linux-release-profile | 590.955 | PASS |
| helper-dev-cold | 75.646 | PASS |
| helper-release-rebuild | 38.981 | PASS |
| helper-release-controlled | 31.919 | PASS |
| helper-release-repair | 30.265 | PASS |
| windows-helper-profile-check | 19.265 | PASS |
| helper-dev-controlled | 2.970 | PASS |
| workflow-windows-freshness | 2.969 | PASS |
| workflow-linux-final | 2.318 | PASS |
| helper-dev-rebuild | 2.218 | PASS |
| windows-fingerprint-repair-build | 2.000 | PASS |
| windows-fingerprint-before | 1.281 | PASS |
| windows-helper-warm-check | 1.063 | PASS |
| workflow-windows-final | 1.062 | PASS |
| workflow-windows | 1.051 | PASS |
| workflow-windows-cpu | 1.031 | PASS |
| workflow-windows-python | 1.031 | PASS |
| workflow-linux | 0.966 | PASS |
| windows-fingerprint-after | 0.781 | PASS |
| timing-html-windows | 0.750 | PASS |
| old-runner-node-missing | 0.521 | FAIL |
| helper-dev-fresh | 0.415 | PASS |
| automatic-retrospective | 0.125 | PASS |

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
      "reason": "Process exited 1; retained, including failures preceding fixes."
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
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication."
  ]
}
```
