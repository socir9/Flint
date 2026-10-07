# Windows release console window

The published and installed Windows 0.1.1 app has PE subsystem 3 (Console).
Launching it from Explorer therefore allocates a console. This is independent
of the GLib-GIO warnings about missing manifests of registered Windows games.

The release app now uses Rust's Windows GUI subsystem attribute; debug builds
retain console diagnostics. The independent update helper remains Console.
An actual PE gate after the release build prevents either role from regressing.
The full local private Windows matrix also verifies captured app/helper JSON,
Slint callbacks, updater diagnostics and synthetic media after this change.

No installed signed executable was patched, no new installer was published,
and no public feed artifact was replaced. Source changes are client-only;
Linux ignores this Windows-specific attribute. Separate operator publication
is required before the existing installed release receives the fix.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify-windows-subsystem.py C:/Users/scr/AppData/Local/Programs/OrbitChat-Rust/runtime/orbitchat.exe C:/Users/scr/AppData/Local/Programs/OrbitChat-Rust/runtime/orbitchat-update.exe",
      "environment": "Actual installed signed public release 0.1.1; read-only PE inspection",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/windows-console-fix/red-installed-console.log",
      "reason": "Expected regression: app 3/helper 3; release app should be GUI 2. Existing signed installation retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments @('python','scripts/verify.py','--private-runtime','--public-trust',<reviewed-public-policy>,'--output','artifacts/windows-console-fix/windows-verification.json')",
      "environment": "Local Windows Rust/MSVC/GStreamer, isolated windows-console-fix source from integration 07e8727; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/windows-console-fix/windows-verification.json; windows-verify.log",
      "reason": "29 actual commands exited 0: fmt/check/tests/strict Clippy/script contracts/release build, actual PE app 2/helper 3, captured private identity/negative guard, headless Slint and synthetic media. Independent source review found no Critical/Important issue."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Initial scripts/verify.py invocation in the new worktree",
      "environment": "Fresh isolated worktree before npm tooling installation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/windows-console-fix/windows-verification-missing-tool-dependency.json; windows-verify-missing-tool-dependency.log",
      "reason": "Two Node contract tests lacked js-yaml. npm ci --prefix .. --ignore-scripts --no-audit --no-fund installed the existing locked tools; complete matrix rerun passed. No shipped JavaScript runtime added."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN - Linux runtime rebuild",
      "environment": "Not executed for this Windows-only fix",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Crate attribute is cfg-gated to Windows release builds; verification command is Windows-only. No Linux behavior change."
    }
  ],
  "limitations": [
    "HOSTED_CI NOT USED AS VALIDATION SOURCE.",
    "No visible host GUI, hardware devices or interactive desktop acceptance under headless policy.",
    "Published/installed 0.1.1 binaries remain unchanged; this source fix requires separately authorized packaging/publication."
  ]
}
```
