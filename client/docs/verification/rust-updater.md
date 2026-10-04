# PR #121 native updater — implementation and local evidence

Status: B1 core, B2 portable transactions and B3 pacman handoff complete; Slint UI/package integration remains in progress. No production feed, private signing key,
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
    }
  ],
  "limitations": [
    "Slint updater controls, production-package helper inclusion and final release matrices remain incomplete.",
    "Updater handoff tests use owned native synthetic installations; full packaged Slint update/start acceptance is pending.",
    "Public trust defaults to no production source or keys. No real update published.",
    "No hosted CI validation or physical-device/desktop acceptance."
  ]
}
```
