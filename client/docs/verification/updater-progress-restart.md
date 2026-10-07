# Update progress, explicit restart and Windows directory locks

Version0.1.3 adds real byte progress, running-version About and OrbitChat copyright.
Install prepares a verified transaction while the app stays open; Restart now and
Later are separate. Cancellation before commit stops only the gated owned worker;
after a full commit line, response loss preserves the approved restart. Deferred
metadata is checked fresh before acknowledgement and again on apply; failures
after owner exit use signed recovery. Unarmed preparation does not force startup recovery.

![Actual headless About and prepared-update state](../images/updater-progress/ready.png)
![Actual headless download-progress fixture](../images/updater-progress/downloading.png)

## Actual user symptom

Read-only inspection found runtime and Windows registration still at0.1.1 and
two rolled-back journals with code`io`, phase`moving-old`. The actual installed
Start-menu shortcut points to runtime/orbitchat.exe and sets cwd to runtime.
The old helper inherited that cwd and pinned the directory it needed to move.
The isolated Windows regression reproduces the rename failure and proves that
choosing the sibling working directory permits replacement. Earlier accepted
tests launched outside the installation, so did not cover this installed shortcut.

Updater processes now choose safe working directories, as do new Setup shortcuts.
Failure notices identify the still-running version and stop automatic retry loops.
The compiled version comes from CARGO_PKG_VERSION, not remote metadata or registry.
Copyright removes the personal name only from product UI; vendor/license notices remain.
The app is multithreaded: Slint UI plus a two-worker Tokio application runtime,
media workers and an independent native updater process.

## Review and validation boundary

Review found and fixed stale deferred preparation, unconfirmed cancellation,
post-commit response loss and modal actions escaping restart freeze. Actual
process tests cover commit/cancel/EOF and confirmed child cleanup. Slint tests
cover real progress, Later, new work during handoff, fresh retry, the final modal
input guard, and the runtime version. No host GUI or physical media device was opened.

The current Windows synthetic protocol run passed all10 cases. Arch's first
synthetic run hit a harness outer timeout: live process evidence shows hashing
running at one CPU, completed preparation around109s and owner handoff around203s,
not a deadlocked pipe/lock. The former180s watchdog was shorter than the four
bounded150s UI operations; it is now630s. Production timeouts, crypto and locking
are unchanged. Corrected Arch lifecycle replay is pending in this preliminary report.

Merge and live publication are authorized by the user only after local acceptance.
Backend, data, Caddy and network configuration are outside scope.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify.py --output artifacts/updater-progress/windows-final.json",
      "environment": "Local Windows MSVC/GStreamer; native-cargo.ps1; headless only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/windows-final.json",
      "reason": "All 30 child commands exited0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "bash scripts/verify-arch.sh",
      "environment": "Owned orbitchat-slint-arch Docker guest; named local Cargo caches",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/arch-final.log",
      "reason": "All 24 quality commands plus actual pacman install/start/recovery/uninstall and offscreen llvmpipe passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-progress/run-final-focused.py",
      "environment": "Local Windows; frozen current source inventory",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/focused-windows.json",
      "reason": "Final current-source clippy/test/build, actual Slint progress/restart/modal guards and all10 synthetic updater cases passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-progress/run-final-focused.py",
      "environment": "Owned Arch guest; frozen current source inventory",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/focused-arch.json",
      "reason": "First7 commands passed. Synthetic valid case hit obsolete180s outer owner watchdog during measured CPU-bound debug verification, before operation budget elapsed. Watchdog corrected to4*150+30; real archived-byte replay pending."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Archived signed synthetic-pair replay with corrected owner watchdog",
      "environment": "Owned network-none Arch guests, loopback HTTPS only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/arch-live-debug",
      "reason": "In progress; no release/merge claim until terminal evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/test_windows_update_workdir.py",
      "environment": "Owned temporary directories and hidden Python subprocesses",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/windows-final.log",
      "reason": "2/2: inherited runtime cwd prevents rename; sibling cwd permits it."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify.py --output artifacts/updater-progress/windows-matrix.json",
      "environment": "Initial fresh task worktree",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/windows-matrix.log",
      "reason": "Missing local js-yaml tool dependency; npm ci resolved it; final matrix passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "bash scripts/verify-arch.sh (initial run)",
      "environment": "Owned orbitchat-updater-progress-013 guest",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-progress/arch-matrix.log",
      "reason": "Stopped own superseded release build after review fixes; exit143. Final matrix passed."
    }
  ],
  "limitations": [
    "HOSTED_CI: NOT USED FOR VALIDATION.",
    "Synthetic0.1.0/0.1.1 pairs exercise current0.1.3 source; they do not qualify historical/public binaries.",
    "Signed0.1.3 packages and live publication pending completion of local acceptance.",
    "Real user installation/profiles untouched; installed binary remains0.1.1.",
    "Physical devices, desktop polkit UI and hardware GPU acceptance NOT RUN."
  ]
}
```
