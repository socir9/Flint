# Linux updater restart identity repair

The application-menu launcher used `/usr/bin/flint`, a regular-file alias of
`/usr/bin/orbitchat-rust`. The installed helper compared `/proc/PID/exe` only
against the legacy name, producing `Restart context does not belong to invoking app`.
Skipping an intermediate release is not required to reproduce this mismatch.

The helper accepts only the explicitly installed alias with byte-for-byte equality
to the legacy executable and matching live device/inode. Identity is rechecked
after environment capture. UID, process-generation, profile and environment guards
remain active. Identical copies outside the approved paths, replaced processes and
different alias bytes are rejected. The launcher uses the legacy entry point so
it also interoperates with older installed helpers.

The Linux regression launches synthetic sleep processes under both names, proves
the old single-name check rejects the menu alias, then checks acceptance and
negative cases. It accesses no real display/session/media device. The final
regression additionally rejects altered content of the same size.

The corrective package reuses the exact previously published 0.2.9 application
binary and rebuilds only the helper, launcher and package revision. Both executable
identities remain 0.2.9. See SOURCE.json for separate application/helper provenance.

Recovery: fully exit Flint (including its background process), run
`/usr/bin/orbitchat-rust`, and retry the update. A running older helper cannot be
fixed merely by publishing another candidate to the feed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--release\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\", \"--lib\", \"linux_launcher_alias_identity_regression\", \"--\", \"--nocapture\"]",
      "environment": "Owned headless environment; no display or host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-updater-restart-evidence/linux-regression.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update\"]",
      "environment": "Owned headless environment; no display or host media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-updater-restart-evidence/windows-helper-check.json"
    }
  ],
  "limitations": [
    "Linux regression uses real synthetic /proc executable identities; no visible desktop, GUI installation or polkit prompt was exercised.",
    "Windows: helper cargo check only; the changed runtime path is Linux-only. Android unchanged.",
    "Hosted CI is not local process evidence.",
    "Existing installed helpers cannot repair themselves before handoff: fully exit Flint, launch /usr/bin/orbitchat-rust and retry, or install the corrected Arch package.",
    "Signed stable native/Android feeds and immutable prior payloads remain unchanged. The correction is a separate Arch package revision 0.2.9-3; it is not a new semantic application version."
  ]
}
```
