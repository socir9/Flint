# Windows file drop fix

Windows Slint 1.18.1 uses Winit, whose adapter ignores native DroppedFile events. The existing test invoked the attachment callback directly and did not cover this boundary.

The Windows window event filter now collects per-file DroppedFile events into one attachment batch, checks the actual Slint chat drop rectangle in logical coordinates, and calls the existing attachment callback. The callback retains file validation and manual Send. Pending batches are rejected after navigating away from the original conversation. The Slint component publishes its drop rectangle on initialization and subsequent changes.

Focused result: 3 drop tests PASS (native-event bridge, attachment callback, original draft/no automatic send). No installed application or update feed was changed.

Intermediate failures are retained in the external task report, rather than replaced with successful receipts: `I:/OrbitChat-cache/reports/windows-native-file-drop/TASK_REPORT.md`. They cover the initial lock-file update, compiler errors during implementation, and the regression finding that the drop region also needs initial publication. Failed receipt names: `windows-drop-events-fixed.json`, `windows-drop-events-offline.json`, `windows-drop-events-output.json`, `windows-drop-events-region-notify.json`, `windows-drop-events-region.json`, `windows-drop-events-regression.json`, `windows-drop-events-rendered.json`, `windows-drop-events.json`.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"drop\", \"--\", \"--nocapture\"]",
      "environment": "Windows x86_64; local headless process; Slint 1.18.1; no visible host window",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\windows-native-file-drop\\windows-all-drop-tests.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"screenshare/src/windows_file_drop.rs\"]",
      "environment": "Windows x86_64; local headless process; Slint 1.18.1; no visible host window",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\windows-native-file-drop\\windows-drop-format-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\"]",
      "environment": "Windows x86_64; local headless process; Slint 1.18.1; no visible host window",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\windows-native-file-drop\\windows-drop-diff-final.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Drag files from Explorer into a running Flint window",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "NOT RUN: no visible GUI or host desktop automation in this fix."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --test native_file_drop -- --ignored --nocapture",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "NOT RUN: Windows event bridge is cfg(windows); Linux Qt drop handling is unchanged."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "Android build/device drag-and-drop validation",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "NOT RUN: Windows-specific fix; no Android native drop bridge changed."
    }
  ],
  "limitations": [
    "Synthetic Winit DroppedFile events test the production bridge and actual compiled UI with a software window. This is not an Explorer/OLE end-to-end test.",
    "Hosted CI, production packaging, signing, updater publication and installation are NOT RUN for this focused fix."
  ]
}
```
