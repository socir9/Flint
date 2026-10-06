# Updater automation and installation metadata

Small follow-up from integration `acfbcf89ffec6f0d8f680905c0ed8d134999b3ba`.
Product stays 0.1.1; backend/DB/LiveKit/main unchanged. New client/helper binaries
are local validation outputs, not replacements for the public 0.1.1 artifacts.
Only signed metadata renewal may change the live current manifest.

Windows metadata uses the canonical existing 64-bit HKCU Inno AppId, validates
the exact root/runtime and retained uninstaller, writes only DisplayVersion,
and persists a nonfatal metadata-sync receipt. Recovery uses the actual validated
current marker, including when revisiting older terminal journals.

Configured native bindings schedule check after25s/every6h, chain download and
verification without opening a modal, and leave install/restart user-controlled.
Windows downloaded EXEs now receive OS Authenticode verification before Ready;
Arch still requires rollback package and pkexec/pacman at installation.

Private stable default is720h; the existing verifier limit is inclusive30days.
Metadata-only refresh preserves key/version/artifacts, validates locally, uses
the protected Windows provider and public-only SSH CAS, retains old current and
refetches/verifies the public result. See [UPDATES.md](../UPDATES.md).

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test -p orbitchat-update-core windows_metadata --locked","environment":"Local Windows; real exclusively owned temporary HKCU test keys; no existing AppId mutation","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/updater-metadata/registry-green-v3.log","reason":"Four native registry tests: existing update/rollback, no key, foreign/ambiguous and portable sibling; exit0."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test -p orbitchat-release --test publication --locked; cargo test -p orbitchat-update-core --test manifest --locked","environment":"Local Rust; owned fixtures; no release private key","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/updater-metadata/expiry-green.log; manifest-boundary.log","reason":"Publication10pass/1 explicitly ignored real-private fixture; manifest7pass including inclusive30days, >30days, expiry/signature negatives."},
    {"platform":"Windows","kind":"automated","area":"client","command":"orbitchat.exe --verify-updater via scripts/native-cargo.ps1","environment":"Local release build, disabled-trust test helper; actual headless Slint; no feed/devices","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/updater-metadata/automatic-ui-development.log","reason":"Actual startup/periodic callbacks, quiet network/verification failures, no-update, available/download/ready, no popup/restart plus retained manual guards; exit0."},
    {"platform":"Windows","kind":"automated","area":"client","command":"native-cargo.ps1 cargo clippy --workspace --all-targets --all-features --locked -- -D warnings","environment":"Local Windows Rust/MSVC/GStreamer","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/updater-metadata/clippy-development-v2.log","reason":"Actual strict Clippy exit0 after correcting callback formatting; failed initial log retained."},
    {"platform":"Linux","kind":"automated","area":"client","command":"python scripts/test_manifest_refresh.py","environment":"Windows driver and controlled local Linux Docker metadata writer; no keys/server","result":"PASS","source":"self-reported","artifact":"Local tool output","reason":"Immutable identity/key negatives and actual atomic stale-CAS preservation/public-metadata-only writer;2tests exit0."},
    {"platform":"Linux","kind":"automated","area":"client","command":"Final native Arch build/controller/pacman regression","environment":"Owned local Arch Docker","result":"NOT RUN","source":"self-reported","artifact":"Final process receipts pending","reason":"This checkpoint records completed focused development tests; final platform/installed acceptance follows clean source freeze."}
  ],
  "limitations": ["Final genuine installed0.1.0→localnew0.1.1 DisplayVersion and rollback acceptance pending at this source checkpoint.","No new application binaries published to live feed.","HOSTED_CI NOT USED FOR VALIDATION.","Physical/interactive device or desktop acceptance not run under headless policy."]
}
```
