## Summary

Fix [Dependabot alert #309](https://github.com/socir9/Flint/security/dependabot/309): `zip` was pinned at 8.6.0 in `update-core` and `release-tool`, vulnerable to [GHSA-m665-v7pm-7grj](https://github.com/advisories/GHSA-m665-v7pm-7grj) / CVE-2026-115905 (`<= 9.0.4`, patched in 9.0.5).

- Upgraded both manifests to `zip = "=9.9.0"` (latest stable, MSRV 1.89; project MSRV is 1.92) and refreshed `screenshare/Cargo.lock`.
- Adapted `archive.rs` to the 9.x API: `ZipEntry::name` now returns `Result<Cow<str>>`.
- Updated the transitive build dependency `webrtc-sys-build` 0.3.19 -> 0.3.22, which removes the second vulnerable `zip 0.6.6` from the lockfile.
- Added dual-header ("zip cloaking") regression tests: the central directory name is authoritative for both inventory and extraction, and an unsafe central name is rejected even when the local header is benign.

Updater audit (update-core, update-helper, release-tool): ZIP entries are only parsed through `ZipArchive` (central directory), never the streaming reader; names pass `safe_path` (ASCII, no traversal, no drive/ADS/reserved names, case-insensitive duplicate check); extraction uses `cap-std` capabilities with no-follow opens, `create_new`, reparse-point rejection and directory checks; limits are 20k files, 1 GiB per file, 8 GiB total with declared-size enforcement; symlinks, special files, privileged modes and encrypted entries are rejected; package bytes are hash-verified and the manifest is Ed25519-verified before extraction; installation is a journaled rename transaction with rollback and recovery. No additional gap was found for this advisory class.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo check -p orbitchat-update-core -p orbitchat-release --all-targets --locked --manifest-path screenshare/Cargo.toml","environment":"Rust 1.98, Windows, zip 9.9.0","result":"PASS","source":"self-reported","artifact":"none","reason":"Compiles with the 9.x API change."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo clippy -p orbitchat-update-core -p orbitchat-release --all-targets --locked --manifest-path screenshare/Cargo.toml","environment":"Rust 1.98, Windows","result":"PASS","source":"self-reported","artifact":"none","reason":"No warnings."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test -p orbitchat-update-core --lib --test archive --locked --manifest-path screenshare/Cargo.toml","environment":"Rust 1.98, Windows","result":"PASS","source":"self-reported","artifact":"none","reason":"10 unit tests and 5 archive tests pass, including dual-header extraction and rejection."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test -p orbitchat-update-core -p orbitchat-release --locked --manifest-path screenshare/Cargo.toml","environment":"Rust 1.98, Windows","result":"PASS","source":"self-reported","artifact":"none","reason":"Full update-core and release-tool suites pass."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"python osv_audit.py screenshare/Cargo.lock (OSV batch API against the RustSec/GHSA database)","environment":"OSV API, Cargo.lock after update","result":"PASS","source":"self-reported","artifact":"none","reason":"Before: zip 8.6.0 and 0.6.6 flagged with GHSA-m665-v7pm-7grj. After: only zip 9.9.0, no ZIP advisory. 42 non-ZIP advisories remain in other crates."},
    {"platform":"Linux","kind":"automated","area":"integration","command":"CI workflows on the pull request","environment":"GitHub Actions","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Pull request not yet executed at submission."}
  ],
  "limitations": ["Alert #309 stays open until the fix reaches main and Dependabot re-scans.", "The webrtc-sys-build patch update is validated by cargo metadata --locked; the full WebRTC build was not rerun.", "Non-ZIP advisories in rustls, zstd, serde_json and others are outside this task and remain."]
}
```
