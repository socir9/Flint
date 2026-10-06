# Updater automation and installation metadata

Small follow-up from integration `acfbcf89ffec6f0d8f680905c0ed8d134999b3ba`.
Product stays 0.1.1; backend/DB/LiveKit/main unchanged. New client/helper binaries
are local validation outputs, not replacements for the public 0.1.1 artifacts.
Only signed metadata renewal may change the live current manifest.

Windows metadata uses the canonical existing 64-bit HKCU Inno AppId, validates
the exact root/runtime and retained uninstaller, writes only DisplayVersion,
and persists a nonfatal metadata-sync receipt. Recovery uses the actual validated
current marker, including when revisiting older terminal journals.

Configured native bindings schedule check after 25s/every 6h, chain download and
verification without opening a modal, and leave install/restart user-controlled.
Windows downloaded EXEs now receive OS Authenticode verification before Ready;
Arch still requires rollback package and pkexec/pacman at installation.

Private stable default is 720h; the existing verifier limit is inclusive 30 days.
Metadata-only refresh preserves key/version/artifacts, validates locally, uses
the protected Windows provider and public-only SSH CAS, retains old current and
refetches/verifies the public result. See [UPDATES.md](../UPDATES.md).

## Final local result

Installed acceptance source: `b06e045e7835c93057a0918f87391f5aaf602086`.
Windows 28/28 and Arch 24/24 native
quality commands exited0. Full Arch packaging/install/start/uninstall and its
existing isolated updater transaction passed. Genuine installed Windows
acceptance: 5/5 including DisplayVersion 1 after legacy-helper handoff and
DisplayVersion 0 after rollback/rejection, with unchanged installer identity.

Independent source review identified and resolved the legacy-helper gap, silent
worker errors and premature nonterminal completion. No remaining Critical or
Important finding. Worker output is retained in its own capability directory;
metadata-only errors cannot change the runtime transaction outcome.

The live metadata-only CAS succeeded; current remains 0.1.1, with unchanged
immutable artifacts/key and 720h validity until 2026-11-05T19:48:31.450747500Z.
Only current metadata and its retained history changed on the server. No
application binaries, backend source/services, DB, LiveKit, Caddy or main changed.

## Final Authenticode regression

Final executable quality SHA: `ef436068d3dced1e1baf5d1d68844c5eefc4fe98`. Both complete platform
matrices passed again. An extra actual positive download found Windows
Get-AuthenticodeSignature cannot inspect a staged executable held writable.
The fix closes that handle, opens a capability read-only handle denying writes
and deletion, checks its hash against the verified ZIP member and keeps the
handle through OS/publisher verification. Actual valid/unsigned/foreign-certificate
pre-Ready cases passed. Source review found no Critical/Important defect.

The genuine installed five-case acceptance and signed local fixture are from
b06; this final delta only affects pre-Ready signature verification. Both
sources are explicitly identified below. No new live application binary was
published. Final evidence-only commits do not alter these executable sources.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments python scripts/verify.py --private-runtime --public-trust artifacts/updater-metadata/public-trust.json --output artifacts/updater-metadata-final/windows-verification.json",
      "environment": "Local Windows; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/windows-verification.json; windows-final-quality.log",
      "reason": "28 commands exited0: fmt/check/test/strict all-feature Clippy, contracts/scripts, release build, actual Slint controls/fonts/automatic updater and synthetic media."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run orbitchat-slint-arch bash scripts/verify-arch.sh (owned mounts, ORBITCHAT_PRIVATE_RUNTIME_VERIFY=1, reviewed public policy)",
      "environment": "Local Linux; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/arch-verification.json; arch-final-quality.log; arch-package-evidence.json; arch-transaction-evidence.json",
      "reason": "24 native quality commands exited0; unfiltered RustSec/npm audits, real isolated pacman updater regression, package/exact installed bytes/start/uninstall, private guard, Slint/media and llvmpipe software WGPU; full Docker command retained in process evidence."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/package.py windows --output artifacts/updater-metadata-final/unsigned-windows; python artifacts/updater-metadata-final/prepare-local-candidate.py",
      "environment": "Local Windows; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/windows-package-process.json; local-candidate-process.json; signed-local/FINAL_PROVENANCE.json",
      "reason": "Package and canonical OS Authenticode/Ed25519/local-only feed phases exited0; final executable provenance binds the tested source; no live binary publication."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-metadata-final/controlled-installed-acceptance.py local",
      "environment": "Local Windows; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/isolated-installed-updater/manifest.json; installed-acceptance.log; valid-metadata-sync.json",
      "reason": "5 actual installed cases exited0: genuine Setup0.1.0/legacy helper to runtime0.1.1/DisplayVersion1; restart failure/interruption rollback0; unsigned/wrong-certificate rejections. Installer identity, profile and uninstall preserved."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked (included in native verification)",
      "environment": "Local Windows; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/windows-final-quality.log",
      "reason": "Real exclusive HKCU tests cover version/rollback, absent entry/no-create, foreign/ambiguous preservation and portable sibling rejection; manifest tests retain exact30d/>30d/expiry/signature negatives."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/test_live_update_inputs.py; python scripts/test_manifest_refresh.py",
      "environment": "Local Windows; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/harness-regression.log; refresh-script-tests.log",
      "reason": "16 harness tests and2 refresh tests exited0; actual metadata writer runs in local isolated Linux Docker; stale CAS leaves objects/current untouched."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "refresh-native-manifest.py --public-trust <reviewed public policy> --authority-tool <local release authority> --private-key-provider <existing DPAPI directory> --expected-sha efa253dc45b6482e320b0c7062c9666806a41e10 --output artifacts/updater-metadata/refresh-live-v2 --ssh-target scr@192.168.1.16 --ssh-password-prompt",
      "environment": "Trusted local Windows signing host, reviewed clean efa253d metadata script; live public-only publication",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata/refresh-live-v2/receipt.json",
      "reason": "Real protected-provider signing and public-only metadata CAS/refetch verification exited0. Same0.1.1/artifact URLs/hashes/key; expiry2026-11-05T19:48:31.450747500Z. Private key stayed on Windows."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-metadata-final/verify-public-current.py",
      "environment": "Local Windows; clean b06e045e7835c93057a0918f87391f5aaf602086; owned headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/public-current-verification.log",
      "reason": "Public current bytes equal the verified refresh receipt; Ed25519/hash/version/time verification exited0; SHA256 b381b5646c20febcfb1cd5cf76ade473e0b3f5f06874e428595116ab163b00f6."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-metadata/controlled-installed-acceptance.py local",
      "environment": "Retained development regression before legacy compatibility fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata/installed-acceptance.log",
      "reason": "Initial efa253d real runtime update succeeded but retained DisplayVersion0 because installed legacy helper performed handoff. Resolved by verified independent new-runtime metadata worker; final5-case rerun passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments python scripts/verify.py --private-runtime --public-trust artifacts/updater-metadata/public-trust.json --output artifacts/updater-metadata-ef/windows-verification.json",
      "environment": "Local headless; clean executable source ef436068d3dced1e1baf5d1d68844c5eefc4fe98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-ef/windows-verification.json; windows-final-quality.log",
      "reason": "28/28 commands exited0 after the final Windows-only Authenticode fix; fmt/check/test/strict Clippy/release/Slint automatic callbacks/private guard/media."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run orbitchat-slint-arch bash scripts/verify-arch.sh (owned mounts, ORBITCHAT_PRIVATE_RUNTIME_VERIFY=1)",
      "environment": "Local headless; clean executable source ef436068d3dced1e1baf5d1d68844c5eefc4fe98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-ef/arch-verification.json; arch-final-quality.log; arch-package-evidence.json; arch-transaction-evidence.json",
      "reason": "24/24 quality commands and complete Arch package/install/start/uninstall/media/software WGPU passed again after final source freeze; existing pacman transaction and dependency audits retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-metadata-ef/verify-download-authority.py",
      "environment": "Local headless; clean executable source ef436068d3dced1e1baf5d1d68844c5eefc4fe98",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-ef/pre-ready-authority.json; pre-ready-authority-process.log",
      "reason": "Actual current helper accepts signed valid0.1.1 ZIP and rejects correctly metadata-signed unsigned/foreign-certificate payloads before downloaded/Ready. Only local loopback HTTPS; payload from genuine b06 fixture; no installation/publication."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-metadata-final/check-current-helper-positive.py",
      "environment": "Local b06 actual helper and correctly OS-signed valid ZIP",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/updater-metadata-final/current-helper-positive-process.log",
      "reason": "Additional positive pre-Ready check discovered the extracted file still held writable; Windows signature inspection failed. Fixed by reopening read-only, denying mutation/deletion and checking original ZIP member hash; ef positive plus both negative cases passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/updater-metadata-final/check-current-helper-negative.py wrong-certificate",
      "environment": "Supplemental active-fixture probe after the five-case installed suite",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Local command output; no verifier invoked",
      "reason": "Owned fixture had already uninstalled; precondition stopped this probe. The final ef three-case standalone suite separately executed and passed actual foreign-certificate rejection."
    }
  ],
  "limitations": [
    "HOSTED_CI NOT USED AS VALIDATION SOURCE; automatic push-triggered workflows do not authenticate these local results.",
    "Public0.1.1 application binaries remain the original release128 bytes; this PR implementation is local/tested and requires a separate operator publication decision.",
    "No Task Scheduler job or unattended SSH publisher permissions installed; signing host must be running for scheduled refresh.",
    "Physical devices, interactive wizard and Intel/AMD hardware validation NOT RUN under headless policy.",
    "Arch pacman/polkit semantics tested with owned isolated fixture transactions; interactive authentication prompt NOT RUN.",
    "Genuine installed five-case acceptance used b06 signed runtime; final ef changes only Windows pre-Ready verification, independently tested with actual positive/negative packages. Original installer/registry/worker paths are unchanged by that delta."
  ]
}
```
