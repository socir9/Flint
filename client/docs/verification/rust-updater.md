# PR #121 native updater — implementation and local evidence

Status: native updater core/control and Windows/Arch Release package acceptance pass locally. Final post-cleanup Windows/Arch/Integration matrices passed twice at df91dd8; see rust-final-local.md. No production feed, private signing key,
publication or production installation is used.

## Security contract and boundaries

The legacy reference verifies Ed25519 over recursively sorted canonical JSON,
trusted SPKI public keys, a 256 KiB manifest limit, a maximum 30-day validity
window with five minutes of clock tolerance, same-origin HTTPS/feed-path URLs,
artifact size/hash, and a monotonically increasing highest observed release.
An installation below minimumSupportedVersion is incompatible. These requirements
remain in the Rust implementation; old tests are retained until replacements pass.

The native protocol uses schemaVersion 2 and windows-zip/linux-pacman artifacts
at a separate native-update-manifest.json endpoint. This avoids mistaking an
Electron/NSIS package for a native portable package. Metadata/archives are verified
before extraction or handoff. Runtime trust is embedded public configuration and
defaults to an empty, disabled feed/key set. Test signing keys exist only in tests.

The updater core is a separate Rust workspace library, and the process handoff
helper will depend only on that core. This keeps multimedia/Slint/native DLLs out
of the helper that must survive replacement of the application's directory.
Filesystem operations use an opened directory capability, reject redirected
roots and archive links/traversal, and retain recoverable transaction state.
Unknown installation files are preserved or make automatic replacement fail
closed; no broad recursive cleanup of operator data is permitted.

Windows portable replacement waits for the owning application to exit, keeps a
verified previous installation, checks new startup and rolls back on failure.
Arch handoff respects pacman ownership and its signature/elevation policy; it
must retain a validated rollback package before an automatic installation.
Interrupted staging/replacement is recovered from owned state, with signature
and artifact revalidation. The observed-version floor is never lowered by rollback.

## Required local acceptance

- Valid update and actual controlled install/start.
- Invalid signature, unknown/weak key, expiry, bad origin/path and version/channel.
- Hash/size mismatch, truncated/interrupted stream, cancellation and redirects.
- Downgrade and concurrent floor writes.
- Corrupt archive, traversal, symlink/hardlink/reparse and extraction bounds.
- Interrupted staging/replacement, rollback and failed handoff.
- Windows and Arch native tests; owned fixtures only. Final package checks in Batch F.

No acceptance is PASS until its exact command exits 0 and is recorded below.

## B1: signed metadata, staging and archives

Local Windows/MSVC and owned Arch/Docker both pass 17 native updater tests and
strict Clippy. Coverage includes an independently signed Node-crypto public fixture
(no private key written), valid/invalid/unknown/weak-key signatures, duplicate JSON,
expiry/channel/source policy, version precedence, durable observed-version floor,
exclusive store lock, corrupt floor, real Windows junction/Linux symlink rejection,
actual loopback HTTP downloads, both hashes/size, redirects/interruption/cancellation,
fresh-directory retry/recovery, ZIP CRC/traversal/case-collision/symlink checks and
pacman path/hook/hardlink restrictions. ZIP and tar.zstd members are read with bounds;
no general-purpose archive unpack operation is used.

Initial failures are preserved: test-key export needed the dependency's alloc feature;
the CRC fixture needed stored compression; and Arch exposed EBADF when fsync was
called on a directory O_PATH capability. The fix opens a readable directory handle
relative to the capability before fsync. Each final process result is recorded below.

The pinned filesystem behavior is documented by the
[cap-fs-ext 4.0.3 API](https://docs.rs/cap-fs-ext/4.0.3/cap_fs_ext/).
Staging is private and capability-scoped; its protection does not claim isolation
from a fully compromised process running as the same OS user. Interrupted/invalid
stages are retained and never offered for execution. No legacy updater is removed
by B1, and platform installation/rollback/UI are not yet accepted.

## B2: portable transactions and independent native helper

22 updater tests pass on Windows and local Arch (21 core plus one real-child
process test). Portable directory-swap fixtures retain the previous complete tree,
recover interruption after either rename, roll back a failed health check without
lowering the floor, reject modified/unowned files, and copy the independent helper
outside directories being replaced. Failed candidates and prior installations are
preserved; no recursive cleanup is performed.

The Rust helper links neither Slint nor multimedia. Actual rustc-built synthetic
child programs verify identity, UI/media command success/failure, bounded output
and timeout cleanup. Windows additionally rejects a mismatched owner PID without
terminating that process. Real package/Slint restart acceptance is still pending.
The default embedded public trust file has no feed or keys; direct helper startup
reports source-unavailable without opening a store or touching the network.

## B3: native Arch package-manager handoff

The local owned Arch container built three native fixture packages with makepkg
and exercised the real pacman adapter without changing its signature/dependency
policy: install/start 0.1.0, signed upgrade/start 0.2.0, failed 0.3.0 media-start
command with rollback to 0.2.0, interruption after package mutation with journal
recovery, and uninstall. The version floor remained 0.3.0. These are actual native
fixture processes and package operations, not full Slint production-package updates.

Both candidate and exact-installed-version rollback metadata must be signed and
fresh before handoff. Rollback cannot lower the floor or be selected as a new
update. The helper reads an existing private invoking-user store, then copies and
reverifies packages in a private root-owned transaction directory. Package identity,
version, owned paths and absence of archive links/hooks are checked. A root store
lock prevents overlapping native transactions. pacman retains its locks, dependency
and signature policy; its mutation process is waited for, never killed on a UI
health timeout. Failed recovery retains packages/journal for the operator.

The future static native feed provides `native-update-manifest.json` plus a fresh,
independently signed `releases/<installed-version>/native-update-manifest.json` for
rollback. Artifacts still obey the same feed-origin/path policy. Missing rollback
metadata blocks automatic Arch installation. No feed or production keys were
configured here. Normal builds accept only embedded public trust; environment/CLI
key overrides are absent. A rollback already in an owned root transaction can be
revalidated historically after metadata expires, solely to restore its prior version.

The independent helper's actual child test also drains excessive output with a
bounded retained buffer. Both OSes pass that regression and strict Clippy. The
private Arch package test is explicitly ignored during ordinary cargo test and
explicitly executed in the guarded owned Docker invocation recorded below.

## B4: actual Slint controls, restart acknowledgement and package wiring

The About dialog now offers check/download/cancel, verified-package state and a
separate compact installation confirmation. In-flight API work, active calls,
recording, upload, media preview, current draft and ready attachments prevent
restart. Confirmation warns about unsent drafts in other conversations. A late
check completion cannot reopen a closed dialog. The UI calls the independent Rust
helper; there is no Electron/Node bridge. A real default helper returns the honest
source-unavailable state without creating a store or contacting a feed.

Windows handoff now requires acknowledgement from the independently started helper,
after verifying the owning application's image/PID, before the UI may close.
Failure/timeout preserves the open application. Native child and transaction tests
cover the acknowledgement identity and process waiting. Owned download cancellation
retains partial staging. A pacman transaction survives UI shutdown and retains its
journal instead of being killed on the UI timeout.

61 regular workspace tests pass on each OS; Arch also explicitly runs the guarded
actual pacman test. Strict Clippy, build, actual Slint updater controls and the
existing UX/DPI regression driver pass. Windows reran the final busy/API guard.
The 21 existing workflow/service-driver contract tests and Python AST checks pass.
One formatting invocation used the repository root instead of the native manifest;
it was corrected with `cargo fmt --manifest-path client/native/Cargo.toml --all`.
Three initial Clippy findings were corrected. Their logs remain preserved.

Actual before screenshots: `artifacts/p9-20261004/updater-before/{windows,linux}`.
These reuse the unchanged P9 UI binary and preserve its exact binary hash. The
Linux capture inherited an older source-SHA label; `inspection-notes.json` records
this explicitly. They are visual before evidence, not final-source build proof.
After states (available/ready/confirm/disabled), all opened at 800x600, 1280x800,
1920x1080: Windows `artifacts/updater-ui/d3e4682e-96f9-4347-9e6c-4a773e6fe3f0`
with the compact confirmation rechecked in
`artifacts/updater-ui/aba2a3ea-af8a-4d00-9538-d34576a1032c`; Arch
`artifacts/updater-ui/c0b94f07-5ebd-427c-b4c0-7707b50bda00`. Text, attribution,
buttons and X fit without clipping. Baselines and prior images remain unchanged.

Package scripts now include the independent helper; Windows records all managed
installation hashes and audits its PE dependencies. The clean-package test uses a
separate working directory and additionally starts a copied standalone helper.
Arch installs `/usr/bin/orbitchat-update`, declares optional polkit handoff support
and adds the guarded transaction test before package installation. These release
package changes are statically checked here; their actual release build/package/
install acceptance is the next checkpoint, not claimed by B4 debug results.

## B5: Release packages and restart correctness

The Windows Release matrix, ZIP construction and fresh extraction/start all exited
0 (`b5-windows-package.json`). The clean runtime used only package/System32 PATH,
verified managed-file hashes and started the updater copied outside the install
alongside its CRT set. Actual Slint UI/UX/fonts/tray/notification/updater and synthetic
media gates passed. Previous packages and reports were copied to the owned
`p10-before-release-20261005` archive before replacement.

Arch passed the Release quality/UI matrix, makepkg, pacman install, installed
UI/fonts/updater/media, actual private SNI/notification protocol tests, ldd,
software Vulkan/WGPU rendering and uninstall (`b5-arch-release-package.json`).
It also reran the real synthetic pacman update/rollback/interruption fixture.
Previous Arch packages/reports remain in `p10-before-arch-release-20261005`.

A controlled native executable replacement reproduced Linux `current_exe()`
returning a `(deleted)` path after package replacement. The UI now retains the
startup path before installation; a second native-process fixture successfully
restarted the replacement through that saved path. On spawn failure the current
window remains open. Restart also preserves the existing gpu/software renderer
choice on both OSes; the helper accepts only those existing renderer arguments.
Its updated process tests (2) and strict Windows/Arch Clippy pass. Current workspace
count is 62 regular tests; the guarded Arch package test is separate.

The Windows Release performance run uses the already-verified `3c6a28b` binary;
the subsequent restart-only fix is outside all measured benchmark paths. The exact
binary hashes remain the measurement identities. Final matrix packages will be
rebuilt from the cleaned final tree. No actual production feed/update/GUI restart
or signing-key publication was performed.

## Final-matrix infrastructure correction

At code checkpoint `37aad7c`, Windows runs 1/2 and Arch run 1 passed. Arch run 2
passed its client/package checks but could not create the next owned backend:
Docker reported all predefined address pools fully subnetted. Inspection found
32 networks; the immediately preceding native fixture network had no endpoints.
That exact empty owned network was released. No historical artifact, container,
volume, image, production resource or host network configuration was deleted.

The fixture teardown now verifies its exact generated project label and empty
endpoint set, then releases only that fixture network. It retains stopped
containers, volumes and reports. Three guard tests cover empty/exact ownership,
foreign/active rejection and invalid project rejection. The checks are part of the
canonical native matrix. Earlier final attempts (including the failure) remain in
`artifacts/final-20261005`; all six final matrices were rerun successfully under a fresh
`final-20261005-networkfix` series from the corrected source. This was a local
fixture network-pool failure, not a client test failure or GitHub artifact quota.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check; cargo test -p orbitchat-update-core --locked -- --nocapture; cargo clippy -p orbitchat-update-core --all-targets --locked -- -D warnings",
      "environment": "Local Windows Rust 1.98 MSVC, isolated filesystem/loopback HTTP fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b1-core-windows-final.json",
      "reason": "17 tests passed and strict Clippy exited 0; process-derived JSON/log retained."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update-core --locked -- --nocapture && cargo clippy -p orbitchat-update-core --all-targets --locked -- -D warnings",
      "environment": "Local owned Arch Docker image, Rust 1.99, no host devices/display",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b1-core-arch-fsync.json",
      "reason": "17 tests passed and strict Clippy exited 0; process-derived JSON/log retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update-core -p orbitchat-update --locked -- --nocapture; cargo clippy -p orbitchat-update-core -p orbitchat-update --all-targets --locked -- -D warnings; cargo build -p orbitchat-update --locked; orbitchat-update --build-info; orbitchat-update check not-opened-because-no-trust 0.1.0",
      "environment": "Local Windows Rust/MSVC; owned temporary directories and actual hidden native fixture children",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b2-windows-final.json",
      "reason": "22 tests, strict Clippy, independent helper build/start and disabled-feed check exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update-core -p orbitchat-update --locked -- --nocapture; cargo clippy -p orbitchat-update-core -p orbitchat-update --all-targets --locked -- -D warnings; cargo build -p orbitchat-update --locked; orbitchat-update --build-info; orbitchat-update check not-opened-because-no-trust 0.1.0",
      "environment": "Local owned Arch Docker; owned temporary directories and actual native fixture children",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b2-arch-final.json",
      "reason": "22 tests, strict Clippy, independent helper build/start and disabled-feed check exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update-core -p orbitchat-update --offline -- --nocapture && ORBITCHAT_ISOLATED_UPDATER=1 cargo test -p orbitchat-update --test arch-native --locked -- --ignored --nocapture && cargo clippy -p orbitchat-update-core -p orbitchat-update --all-targets --locked -- -D warnings",
      "environment": "Local Windows/MSVC or owned Arch Docker; only temporary synthetic native applications, no host UI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b3-pacman-arch.json",
      "reason": "22 regular tests and the explicitly enabled real pacman install/start/rollback/interruption/uninstall test exited 0; Clippy exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check; cargo test -p orbitchat-update-core -p orbitchat-update --locked -- --nocapture; cargo clippy -p orbitchat-update-core -p orbitchat-update --all-targets --locked -- -D warnings",
      "environment": "Local Windows/MSVC or owned Arch Docker; only temporary synthetic native applications, no host UI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b3-windows-final.json",
      "reason": "22 native updater tests and strict Clippy exited 0; Linux-only privileged fixture is not compiled on Windows."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update --lib --locked -- --nocapture; cargo clippy -p orbitchat-update-core -p orbitchat-update --all-targets --locked -- -D warnings",
      "environment": "Local Windows/MSVC or owned Arch Docker; only temporary synthetic native applications, no host UI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b3-bounded-output-windows.log",
      "reason": "Actual native child overflow regression and Clippy exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update --lib --locked -- --nocapture && cargo clippy -p orbitchat-update-core -p orbitchat-update --all-targets --locked -- -D warnings",
      "environment": "Local Windows/MSVC or owned Arch Docker; only temporary synthetic native applications, no host UI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b3-bounded-output-arch.json",
      "reason": "Actual native child overflow regression and Clippy exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --workspace --locked; target/debug/orbitchat.exe --verify-updater; target/debug/orbitchat.exe --verify-ux",
      "environment": "Local Rust/MSVC or owned Arch Docker; headless Slint and synthetic updater fixtures only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b4-all-windows-tests.log",
      "reason": "61 workspace tests exited 0. Companion b4-windows-final-checks.log and b4-windows-busy-guard.log record strict Clippy/build, updater and UX/DPI PASS; final guard and fmt check exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked && cargo clippy --workspace --all-targets --all-features --locked -- -D warnings && cargo build --workspace --locked && /build/debug/orbitchat --verify-updater && /build/debug/orbitchat --verify-ux && ORBITCHAT_ISOLATED_UPDATER=1 cargo test -p orbitchat-update --test arch-native --locked -- --ignored --nocapture",
      "environment": "Local Rust/MSVC or owned Arch Docker; headless Slint and synthetic updater fixtures only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b4-ui-arch.json",
      "reason": "61 regular tests, strict Clippy/build, updater/UX and explicitly enabled real pacman test exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node --test client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs; Python ast.parse for changed packaging/verification scripts",
      "environment": "Local Rust/MSVC or owned Arch Docker; headless Slint and synthetic updater fixtures only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b4-script-contracts.log",
      "reason": "21 existing driver contract tests and all four Python syntax checks exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify.py --output artifacts/p9-20261004/b5-windows-verification.json; python scripts/package.py windows; python scripts/verify-portable-runtime.py",
      "environment": "Local native Windows/MSVC or owned Arch Docker; no host devices/UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b5-windows-package.json",
      "reason": "All three complete process stages exited 0: Release matrix, ZIP and clean runtime/helper/managed hash checks."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python artifacts/p9-20261004/restart-path-fixed-fixture.py && bash scripts/verify-arch.sh",
      "environment": "Local native Windows/MSVC or owned Arch Docker; no host devices/UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b5-arch-release-package.json",
      "reason": "Saved-path native restart, 62 regular tests, Release build, actual updater fixture, package/install/start/protocols/CPU WGPU/ldd/uninstall all exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test -p orbitchat-update --lib --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native Windows/MSVC or owned Arch Docker; no host devices/UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/b5-restart-windows.log",
      "reason": "2 actual-child/renderer-argument process tests and strict Clippy exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/artifacts/p9-20261004/f-final-local.py arch 2",
      "environment": "Owned local Arch Docker plus newly generated backend fixture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005/arch-2/01.log",
      "reason": "Native package/client checks passed; Docker could not create backend network because its default address pools were exhausted. No artifact quota inference."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/test_fixture_networks.py",
      "environment": "Local injected Docker-command fixtures; actual exact empty prior fixture network inspected separately",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/scripts/test_fixture_networks.py",
      "reason": "3 tests prove only an empty exact-owner network may be removed; no storage/prune command is issued."
    }
  ],
  "limitations": [
    "Final Windows/Arch/Integration matrices passed twice from df91dd8; rust-final-local.md contains the final process evidence.",
    "Full update transactions use owned synthetic native installations; production feed and OS GUI restart were not exercised.",
    "Public trust defaults to no production feed or keys; no real update or signature was published.",
    "Physical permission dialogs, assistive consumers and hardware acceptance remain NOT RUN.",
    "No hosted CI validation."
  ]
}
```
