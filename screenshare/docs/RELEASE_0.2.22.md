# Flint 0.2.22 — eight-character passwords and GUI integration

User requested registration/new-password minimum 8, PR/merge, signed update
publication to the existing LAN server, local Windows installer and Linux tar.gz,
and removal of unnecessary client source from that server. The unchanged original
checkout has 394 uncommitted deletions; this task works in the isolated GUI worktree
on `feat/flint-password-8-release`, including the reviewed PR183 implementation.

Password policy: 8 Unicode characters, at most 1024 UTF-8 bytes; username rejection
and Argon2id remain. Login's existing-password boundary stays unchanged. Desktop
and Android share the native validation module. OpenAPI registration/password-change
minimums become 8; no migration or session format change is required.

The backend modification is confined to the two auth modules and their contract.
Production rollout must derive from the actual running API image and preserve its
prior image/configuration/volumes. Client source cleanup requires resolved targets,
size inventory, mount/process checks and a local recoverable archive. Runtime
backend files, credentials, update trust, published binaries and rollback remain.

## Test Evidence

Actual process receipts and publication/readback outcomes are recorded under
`release-0.2.22-evidence/`. A final structured report will retain initial failures,
unexecuted platform/device checks and the Actions budget limitation separately.
No release success is claimed until signatures, artifact hashes, feed activation
and public readback have completed.

Preflight process evidence:

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib registration_tests --timings","environment":"Windows MSVC/Rust 1.98; existing Cargo cache","result":"PASS","source":"self-reported","artifact":"screenshare/docs/release-0.2.22-evidence/client-password-unit-fixed.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml --lib registration_tests --timings","environment":"192.168.1.16 Docker flint-release:0.2.5; Rust 1.99/Clang23; no host devices","result":"PASS","source":"self-reported","artifact":"screenshare/docs/release-0.2.22-evidence/linux-password-unit.json"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"python -m pytest -q tests/unit/test_auth_security.py tests/unit/test_auth_service_errors.py","environment":"Docker orbitchat-issue167-backend:local; current source mounted read-only; 36 tests","result":"PASS","source":"self-reported","artifact":"screenshare/docs/release-0.2.22-evidence/backend-password-unit.json"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib registration_tests --timings","environment":"Windows MSVC; first attempt","result":"FAIL","source":"self-reported","artifact":"screenshare/docs/release-0.2.22-evidence/client-password-unit.json","reason":"An old error-message assertion still expected 12; corrected to 8 and the fixed run passed."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"Hosted GitHub Actions","environment":"Repository Actions budget","result":"NOT RUN","source":"self-reported","artifact":"screenshare/docs/GUI_ZIP_INTEGRATION.md","reason":"Existing PR183 jobs were prevented from starting by Actions budget. New PR and final status are reported separately."}
  ],
  "limitations":["Source preflight does not establish signing/publication, installed GUI, physical Android/media or hosted CI results.","Real production account creation is not used as a disposable test; policy unit/schema/OpenAPI checks do not mutate user data."]
}
```
