# Local native feed handoff

`activate-native-feed.py` runs on Linux with Python 3 and a reviewed,
Linux-compatible `orbitchat-release` verifier. It never connects to a server,
signs metadata, reads private keys or executes package contents. The verifier
performs canonical Ed25519/schema/time/source checks; the wrapper checks package
bytes and the filesystem transition.

Keep the reviewed public trust JSON and verifier outside the uploaded bundle.
Supply explicit local paths. The verifier, public policy, destination and their
ancestors must be owned by the effective operator or root and not group/world-writable.
When running as root, this requires root ownership; it does not trust files owned
by another user. Only root-owned sticky `/tmp` and `/var/tmp` ancestors are exempt
from the directory write-mode restriction; their private children still need
trusted ownership and permissions. The validated verifier descriptor stays open
and is executed through `/proc/self/fd` for every check, so pathname replacement
cannot select another program. Links, hardlinked files and parent traversal are rejected. `renameat2` with
`RENAME_NOREPLACE`, descriptor-relative operations and `fcntl.flock` are required.
An Arch-built verifier's compatibility with another Linux distribution must be
verified separately; a compatible static verifier is suitable.

The bundle contains the canonical locally published feed:

```text
native-update-manifest.json
releases/0.1.2/
  native-update-manifest.json
  OrbitChat-Rust-0.1.2-native-runtime-windows-x86_64.zip
  orbitchat-rust-0.1.2-1-x86_64.pkg.tar.zst
```

The version directory must contain exactly these three files. Setup, public CER,
receipts and instructions belong outside this immutable directory. Signed URLs
must match the external policy's feed URL and these exact versioned filenames.
The signed Arch filename may use another positive integer pacman `pkgrel`, such
as the retained `0.1.0-2` package; that exact signed filename is preserved.

Read the expected SHA256 from the operator's accepted snapshot of the existing
feed's root `native-update-manifest.json`. The default invocation performs a
dry-run using temporary verification snapshots; it does not write the feed:

```sh
python3 activate-native-feed.py \
  --bundle /operator/handoff/native-feed \
  --feed-dir /var/www/html/orbitchat-native \
  --public-trust /operator/trusted/public-trust.json \
  --verifier /operator/trusted/orbitchat-release \
  --expected-current-sha256 ACCEPTED_CURRENT_SHA256
```

After reviewing the dry-run, repeat the same invocation with `--activate`.
The wrapper verifies both artifact sizes, SHA256 and SHA512, requires an
increasing stable version and a nondecreasing signed publication time, stages
and synchronizes the immutable version, retains the exact old current under
`metadata-history/<old-sha256>.json`, and replaces the root current pointer last.
The final transition holds `.publication.lock` and rechecks the exact current
bytes. After package staging and fsync it repeats signature/time verification,
then repeats those bounded checks immediately before each metadata replacement,
including after writing/fsyncing its temporary pointer. Package hashes are not
recomputed for these final freshness checks. If metadata expires during copying,
current and retained metadata remain unchanged and staged objects are retained.
A different current requires a new reviewed snapshot and dry-run.

Current and retained `releases/<current-version>/native-update-manifest.json`
must pass verification now by default. Expired metadata requires a separate authorized
signed renewal first. The retained rollback must bind the same release/artifacts
as current; signed time renewal may differ. Both retained package files must be
present and match their signed sizes, SHA256 and SHA512. Without the renewal option,
the wrapper changes no expiry, historical package or rollback file.

An operator may supply `--rollback-manifest /operator/trusted/renewed-rollback.json`
with an already signed renewal for the current version. It must pass the same
verifier now, preserve the current signing key and every non-time payload field,
and have a nondecreasing publication time. This permits the retained versioned
metadata to be expired: its immutable claims and both package bytes must still
match the authenticated current. The root current itself must remain valid.
During activation the original retained bytes are backed up by SHA256 in
`metadata-history/`, then only that versioned manifest is atomically replaced
with the exact supplied signed bytes under the same publication lock and CAS.
Prior package files never change. Dry-run does not apply the renewal. If the
operation stops after renewal but before current activation, the old current
remains in effect and its retained metadata is fresh; a checked retry can resume.

If a run fails after staging, current remains the activation authority. Inspect
it before retrying. A matching completed version directory can resume while
current still names the old version; differing collisions fail. Generated
`.pending-*`/`.manifest-*` files are retained after failures for inspection.
No historical or unknown files are removed. A fully completed activation is
not replayed with the old CAS: the new current makes that request stale.

## Test boundary

`test_activate_native_feed.py` uses a stub verifier and isolated temporary
directories to test filesystem, digest, version, lock and CAS behavior. It is
not Ed25519 proof. Run it on Linux with `python3 -B -m unittest -v
test_activate_native_feed` from this directory. Windows discovery skips these
Linux-only tests. A genuine signed handoff and the actual verifier require a
separate owned E2E before distribution; live activation is an operator action.
