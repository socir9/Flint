# PR #121 native updater — implementation and local evidence

Status: B1 core complete; B2 platform handoff/UI/package integration in progress. No production feed, private signing key,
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
      "command": "Native platform updater install/start/rollback and UI/package acceptance",
      "environment": "Owned Windows/Arch fixtures only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - B2 remains",
      "reason": "B1 implements core verification and staging only."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Native platform updater install/start/rollback and UI/package acceptance",
      "environment": "Owned Windows/Arch fixtures only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - B2 remains",
      "reason": "B1 implements core verification and staging only."
    }
  ],
  "limitations": [
    "B2 platform installation/rollback/UI remain incomplete.",
    "No real feed, update publication, production changes or hosted CI validation.",
    "Full final-source matrices remain reserved for Batch F."
  ]
}
```
