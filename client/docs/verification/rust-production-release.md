# Native production release and updater

This supersedes the Electron/NSIS release instructions. The canonical release is
the Rust/Slint Windows ZIP plus Arch pacman package. Builds/tests run locally;
HOSTED_CI is NOT USED FOR VALIDATION. The retained Windows signing workflow is a
future protected release entry, validated statically, not a remote test machine.
Its final artifact upload is not update-feed publication.

## Public trust and credentials

Default builds use disabled `development` trust. A reviewed external PUBLIC JSON
file is selected at compile time with `ORBITCHAT_UPDATE_TRUST_FILE`. The same file
must build application/helper and accompany the release operation. Shape:

```json
{
  "profile": "production",
  "source": "https://updates.example/native/",
  "keys": {"release-key-id": "PUBLIC_ED25519_SPKI_BASE64"},
  "windowsPublisher": {
    "name": "EXACT_CERTIFICATE_SIMPLE_NAME",
    "thumbprints": ["REVIEWED_40_HEX_CERTIFICATE_THUMBPRINT"],
    "requireTimestamp": true
  }
}
```

Placeholders must be replaced with reviewed public values. The compiler rejects
unknown/duplicate fields, private/non-SPKI key data and credential-bearing feed
URLs. Runtime repeats strict public-policy validation. There is no runtime
feed/key override. `fixture` is separate compile-time trust used only for labelled
controlled E2E. Production publication rejects fixture package identity.

The operator supplies private material through an existing secure provider.
The PFX import path requires a software RSA key; an existing certificate store
provider uses SignTool without importing/replacing the operator key:

- `SIGNING_CERTIFICATE_THUMBPRINT`: existing `CurrentUser/My` private-key certificate;
  or `SIGNING_CERTIFICATE_PFX_BASE64` and `SIGNING_CERTIFICATE_PASSWORD`.
- `ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64`: Ed25519 PKCS8, matching the reviewed SPKI.

Never commit PFX/P12, private PEM/DER, passwords, token-bearing URLs or secret
environment dumps. Never pass a password/key as a CLI argument. The local
orchestrator gives PFX values only to an isolated signer child, clears them before
SignTool, and sends the metadata key over stdin to the release authority.
Builds/package/provenance checks receive a credential-free environment. No PFX
file is written. Owned temporary certificate/key material is removed; existing
store certificates/keys are preserved. Invalid input errors do not print secrets.

Production credentials are **unavailable** for this task. Real OrbitChat PFX
signing, wrong-password/expired production-PFX execution, actual production TSA
and live production publication remain NOT RUN for that reason. No substitute
production certificate was generated. A valid OS-trusted Microsoft SDK binary
tests the verifier, not OrbitChat certificate ownership.

## One canonical local release flow

1. Build both platforms from the same clean reviewed commit with public production
   trust, without private material. Use `scripts/native-cargo.ps1` on Windows and
   the owned Arch container. Run `scripts/package.py windows|arch`.
2. After local validation, invoke `scripts/release-native.py` from Windows with the
   unsigned Windows ZIP, real Arch package, public config, version/minimum/key ID,
   protected source ref, a new `native/artifacts` output and operator-owned feed
   root. The ref must resolve to the reviewed HEAD (`main` or a protected `v*` tag);
   this task does not create a release tag or merge to main.
3. Unsigned provenance verifies the complete package namespace, source identity,
   owned file inventory and executable state. Only two owned EXEs enter signing.
4. Sign SHA256 using RFC3161, default `http://timestamp.digicert.com`. The timestamp
   token itself is signed and OS-verified; update downloads always require HTTPS.
   Certificate validity, code-signing EKU, CA chain, exact publisher/thumbprint,
   SignTool `/pa /all /tw` and OS signature status must pass. Missing certificate,
   invalid PFX/password, trust or timestamp fails closed.
5. Credential-free repack keeps vendor DLL/license/media files byte-identical,
   recomputes owned hashes, and verifies extracted final EXE trust/provenance.
6. `orbitchat-release manifest` signs schema-2 metadata after validating both final
   distributions, build version/profile/trust identity, Windows Authenticode and
   Arch `.PKGINFO`. Size/SHA256/SHA512 and immutable HTTPS URLs bind final bytes.
7. Renew retained signed rollback metadata if necessary. `orbitchat-release publish`
   copies verified snapshots into `releases/VERSION`, synchronizes objects, then
   atomically replaces `native-update-manifest.json` under the publication lock.
   Existing feeds require `--expected-current-sha256`. Downgrade, stale writer,
   altered bytes, URL substitution or changed immutable objects fails.

Example (all paths/identifiers are public; credentials already in secure provider):

```powershell
python scripts/release-native.py --unsigned-windows PATH_TO_UNSIGNED_ZIP `
  --arch PATH_TO_PACMAN_PACKAGE --public-trust PATH_TO_PUBLIC_JSON `
  --key-id release-key-id --version 0.1.1 --minimum 0.1.0 `
  --source-ref refs/tags/v0.1.1 --output artifacts/release-0.1.1 `
  --feed-dir PATH_TO_OPERATOR_OWNED_NATIVE_FEED `
  --expected-current-sha256 PREVIOUS_POINTER_SHA256
```

The HTTPS server maps that existing owned root; no automatic Caddy, firewall,
router or production service changes are performed. Packages/version directories
are immutable. A crash after committing objects but before pointer replacement
can resume only with byte-identical metadata, exact file set and hashes plus CAS.
Unknown pending objects are preserved for operator inspection, never recursively
pruned by a publication retry. Artifact storage quota is a separate external gate.

## Rotation, rollback metadata and emergency operation

Keep old/new public Ed25519 keys and publisher certificate thumbprints overlapped
through the supported rollback window. First ship a bridge build signed with the
old key/certificate and embedding the reviewed overlap policy. Only then switch
to the new signing key. Publication verifies the installed package's public key
roster and actual candidate Authenticode against both old and new publisher
policies before advancing a production feed. Removing old trust early can strand
installed clients or make rollback impossible and is deliberately rejected.

Retained package bytes never change. Their versioned signed rollback metadata
may expire, so renew only `publishedAt`/`expiresAt` with the retained key:

```powershell
orbitchat-release refresh-manifest --config PUBLIC_JSON `
  --previous-manifest RETAINED_VERSION_METADATA --key-id RETAINED_KEY_ID `
  --key-source stdin --output NEW_SIGNED_ROLLBACK_METADATA
orbitchat-release publish-rollback --config PUBLIC_JSON `
  --manifest NEW_SIGNED_ROLLBACK_METADATA --feed-dir OWNED_NATIVE_FEED `
  --expected-current-sha256 OLD_VERSIONED_METADATA_SHA256
```

The key is piped by the secure provider, never typed into argv. Renewal cannot
change version, artifacts, URLs, hashes, minimum or channel; CAS serializes it
with publication. Normal orchestration renews with its retained current key.
During key rotation the operator renews with the old provider first. Advancing
the current pointer requires fresh verified metadata for the previous version.

An emergency correction is a new increasing version with the same signing,
verification and local matrix. Do not publish an older current version or disable
TLS/signature checks. For an interrupted transaction, retain the verified old
package and journal; startup recovery/recognized helper recovery restores it.
Never manually overwrite a running installation or erase unknown staging data.

## Runtime and actual E2E

The real Slint controller checks/downloads signed bytes through the independent
helper, then asks for confirmation. The old owner releases its profile before
handoff finishes. An installation lock spans independent profiles. App/helper
version/profile/trust must agree. Readiness is bound to transaction nonce, real
PID, version and trust identity, after actual profile/Slint initialization.
Complete means real new startup succeeded. Failure restores and starts the old
version. Windows startup discovers recognized interrupted transactions. Arch
uses pacman/polkit and restarts under the invoking OS account. The protected
transaction retains only validated account/session/profile settings, bound to
the original PID generation and OS identity. The unprivileged process receives
its own HOME/XDG/session environment and must echo the exact profile directory;
raw environment data and auth material are never written to reports.
Cleanup removes only authenticated recognized partial files, preserving unknown
files and sanitized hashes/receipts.

Local genuine fixture N=0.1.0/N+1=0.1.1 acceptance commands:

```text
python client/native/scripts/actual-update-e2e.py windows --series updater-final-windows-v5 --profile debug --require-clean-source
python client/native/scripts/actual-update-arch.py --series updater-final-arch-v5 --profile debug --require-clean-source
```

Each builds actual application/helper binaries and complete packages, serves a
private HTTPS feed, uses real controller/download/verification/handoff/restart,
and records owner/child exit status, versions, hashes, journals and readiness.
No stub helper, canned build-info, production trust override or host GUI/device
access is used. Arch runs a private guest DBus/polkit and actual pacman. The ten
cases cover success, changed artifact/hash/signature, feed-down, incomplete stage,
invalid helper, restart failure, file contention and helper interruption/recovery.
TLS keys remain outside the repository; update signing keys remain in memory.
The Arch contention harness waits for the acknowledged original helper to exit
before releasing its owned pacman lock and starting recovery; a RollingBack
journal phase alone does not prove that the store lock has been released.
Focused kernel pidfd/file-lock regressions executed in an owned Arch guest:
`python scripts/test_actual_update_harness.py`, exit 0, two tests passed.
Receipt: `artifacts/update-context-20261006/arch-harness-locks.json`.
Earlier failed attempts remain retained; final v5 commands above require clean
source and their complete process manifests determine acceptance.

## Test Evidence

Final clean-source matrix commands (run 1 and 2 separately):

```text
python client/native/scripts/run-local-matrix.py windows 1 --series production-final-20261005
python client/native/scripts/run-local-matrix.py windows 2 --series production-final-20261005
python client/native/scripts/run-local-matrix.py arch 1 --series production-final-20261005
python client/native/scripts/run-local-matrix.py arch 2 --series production-final-20261005
python client/native/scripts/run-local-matrix.py integration 1 --series production-final-20261005
python client/native/scripts/run-local-matrix.py integration 2 --series production-final-20261005
```

The driver refuses dirty source and records exact HEAD/image/child exits under
`client/native/artifacts/production-final-20261005/{platform}-{run}/manifest.json`.
These process records and the final PR report determine outcomes; planned
commands alone are never PASS. The matrix retains fmt/check/strict Clippy/tests,
actual Slint/media/API/realtime, security/RustSec/retained npm audits,
package/extracted or installed start and private upload/SFU integration.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --locked -p orbitchat-release -p orbitchat-update-core --test publication --test authority --test config","environment":"Local native Windows Rust; real OS-trusted SDK signature fixture","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/production-release-audit-20261005/reviewed-core-tests.log"},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"node --test client/native/scripts/windows-signing-contract.test.mjs","environment":"Local Windows Node; inline PowerShell parse/provenance tests","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/production-release-audit-20261005/signing-contract-reviewed-green.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked -p orbitchat-update-core -p orbitchat-update --lib --tests","environment":"Owned Arch guest; focused updater regression before final matrix","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/production-release-audit-20261005; runtime worker process exit 0, 30 executed tests"},
    {"platform":"Windows","kind":"automated","area":"client","command":"production PFX signing and live feed publication","environment":"Production credentials unavailable by operator confirmation","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"No actual production certificate/PFX or Ed25519 private material; no substitute certificate created"}
  ],
  "limitations":["Focused evidence precedes the final clean-source matrix; final HEAD/results are in machine manifests and PR report.","Production signing/publication needs actual operator material.","Hosted CI excluded; physical devices/Intel/Linux physical GPU/Wayland acceptance is not inferred."]
}
```
