# Windows updater launcher aliases

The Start-menu shortcut launches Flint.exe, while the detached Windows updater compared its stable owner process image only with orbitchat.exe. The shipped aliases contain identical signed bytes but have different canonical paths, so restart failed before acknowledging the handoff. The regression reproduced the exact process error on Windows.

The helper now accepts only Flint.exe and ScreenShare.exe in the same canonical installation directory, after streaming byte equality with the verified orbitchat.exe. The existing process handle still prevents PID reuse, and wrong names, directories or bytes cannot acknowledge readiness. Installer shortcuts and post-install launch use orbitchat.exe so existing helpers can update successfully. Product display name remains Flint.

The installed user shortcut was backed up and retargeted to orbitchat.exe without replacing binaries or profile data. The source fix is a candidate for a future client release; this patch does not republish immutable 0.2.24 artifacts.

## Test Evidence

24 helper tests and 13 installer tests passed. The earlier expected regression failure is retained. Hosted CI was not dispatched; local results are not hosted CI.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"windows_updater_owner\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows; normal test profile; isolated owned process fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\windows-update-handoff-fix\\red-owner-alias.json",
      "reason": "Expected pre-fix regression: Flint.exe rejected with Owner PID belongs to a different binary; 1 passed, 1 failed, exit 101."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows; normal test profile; isolated owned process fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\windows-update-handoff-fix\\green-owner-alias.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python -m unittest discover -s screenshare/scripts -p test_windows_installer.py",
      "environment": "Windows; installer packaging fixtures; no visible GUI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/OrbitChat-cache/reports/windows-update-installer-tests.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib",
      "environment": "Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Owner comparison and regressions are Windows-only; no Linux behavior changed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Launch repaired Start-menu Flint shortcut; Updates > Scan for updates > Install and restart",
      "environment": "User operated GUI after explicit approval; independent file/journal readback verified 0.2.24, previous 0.2.22, phase complete",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\windows-update-handoff-fix\\installed-update-readback.json"
    }
  ],
  "limitations": [
    "Windows Computer Use unavailable; GUI interactions performed and confirmed by user, installed version and completed journal independently checked.",
    "No new signed release in this PR; existing signed 0.2.24 was installed using the repaired canonical shortcut.",
    "Supplementary Windows metadata sync reports worker-not-started; installed application and update journal are complete."
  ]
}
```
