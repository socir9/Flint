# Native 0.1.10 release preparation

PR #143 is merged into integration at
`03a7c87082ed8ff68ad05725272710ff5a36762d`. The user requested the complete server
delivery: backend, Windows and Linux updates. This preparation changes only the
application/helper version and their two lockfile entries from 0.1.9 to 0.1.10;
dependency versions and implementation remain unchanged. Independent review of
the four replacements passed.

The prior source evidence remains in [native-call-message-actions.md](native-call-message-actions.md).
GitHub Actions annotations explicitly report that its jobs did not start because
the Actions budget prevents further use. Those CI failures are not passing tests.
Local packaging, signatures and actual 0.1.9 to 0.1.10 acceptance are recorded in
the delivery artifacts once executed; this version commit does not claim them.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"python client/native/scripts/test_package_version.py","environment":"Windows/Python; controlled packaging fixture","result":"PASS","source":"self-reported","artifact":"Local process output 8c9480","reason":"Exit 0; 1 test passed"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo metadata --manifest-path client/native/Cargo.toml --no-deps --locked --offline --format-version 1","environment":"Windows/Rust; no network or dependency changes","result":"PASS","source":"self-reported","artifact":"release-010-20261008/version-metadata.json","reason":"Exit 0; application and helper version 0.1.10"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo fmt --manifest-path client/native/Cargo.toml --all -- --check","environment":"Windows/Rust","result":"PASS","source":"self-reported","artifact":"Local process output 8c9480","reason":"Exit 0"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo build --workspace --release --locked","environment":"Owned Arch container","result":"NOT RUN","source":"self-reported","artifact":"Release delivery evidence pending","reason":"Version-source checkpoint; release build follows its merge"}
  ],
  "limitations": ["Package, signature, installer and update acceptance are not asserted by this preparation report.","Hosted CI jobs did not start due to Actions budget; existing local source tests are separate evidence.","Delivery preparation does not activate a public feed or replace production API services."]
}
```
