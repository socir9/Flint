# Flint 0.2.22 — eight-character passwords and GUI integration

Flint 0.2.22 is published for Windows, Arch/Linux and Android. The healthy backend
accepts eight-character new passwords; local EXE/tar.gz and verified public feeds
are available. Scoped client-source cleanup and local recovery copies completed.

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

## Completed delivery

[PR184](https://github.com/socir9/OrbitChat/pull/184) merged normally to integration
as `52ad16f927061f75982e88a52437e73ff4ed397d`; PR183 GUI integration was included
and also closed as merged. Source used for the binaries and clean installer:
`c26bc08028ab8e7f062aadc33dbb835871691181`. Evidence-only followups do not change
the published binaries. Windows, Arch/Linux and Android feeds now serve 0.2.22.

The running API uses image
`sha256:a0e8774973b01f907d9a0190330dbae1287a91aed95105f7371c69bb92bee801`,
derived from the actual prior image with only the three auth-policy lines changed.
Health is green and public readiness returns HTTP 200. PostgreSQL, Redis, MinIO,
LiveKit and Caddy container identities and API volumes were preserved. The prior
API image and native/Android 0.2.21 metadata/packages remain available for rollback.
CAS publication and restored `/var/www/html` owner/mode passed.

Public HTTPS readback hashed all ten selected feed/snapshot/artifact paths against
the locally verified inventory. APK verification confirmed `dev.flint`, versionCode
20222, API28, ARM64 and the unchanged release signer. Headless UI/media probes ran;
installed GUI upgrades and physical Android/device capture were NOT RUN.

Local requested downloads:

| Artifact | Bytes | SHA256 |
|---|---:|---|
| `G:\pobrane\Flint-Setup-0.2.22-x86_64.exe` | 177372904 | `f2ed911bca824bc23fb331e9c0ee3677597eef815537e146d435b84cd97760cd` |
| `G:\pobrane\Flint-0.2.22-linux-x86_64.tar.gz` | 39739663 | `666d1981d9f174411dd99d4f6d8920457b10de715803134ccc511e22efe0d5db` |

The Linux archive is built and headlessly checked in the existing Arch runtime,
retaining its normal system library/FFmpeg dependencies. It is not proof of
installation on every Linux distribution. [Public downloads](https://ghostdrive.zapto.org/native/downloads/0.2.22/).

Server cleanup removed 651 source targets (484042516 bytes), then 161 remaining
code/input-archive files (601430772 bytes, including the temporary first backup).
The final scoped inventory reported zero remaining source files/input archives.
Runtime packages, rollback, backend/deployment files, Cargo caches, targets and
historical evidence/docs were retained. Both verified recovery archives are on
the local PC under `.tmp/release-0.2.22/`; server temporary backup copies were removed.
Their SHA256 values are `147467b8025a8f0e161861cfdf2120e66473d2b05d1101a6961cc0fcf887b49e`
and `63a33b4a9b074518a3052fd67fc88de46f454445c480e7dd0bf0c39f3856b6b4`.

The broader final scan also found five standalone Rust/Kotlin fragments outside
those source directories. They were archived, copied locally with SHA256
`08923b102a876c08602aec3d93d3397deef551d36e1ebf9392ae76bf4011d6f9`,
then removed individually; no running service or runtime package was touched.
Exact paths and process outcome: `client-cleanup-tail-result.json` and
`client-source-cleanup-tail.json` in the evidence directory.

Full command/outcome history, including initial FAILs, is in
[RELEASE_0.2.22_TEST_EVIDENCE.md](RELEASE_0.2.22_TEST_EVIDENCE.md).
Native/Linux/Android production compilation, policy regressions, signatures,
OpenAPI parity, server deployment and public hashes passed. Actions jobs did not
start due to the repository budget. GitGuardian's two Generic Password findings
on PR184 point to the synthetic `current_password` literals in the new unit tests;
no real service credential was included. The fixture now reuses its parameterized
test input instead of introducing an unrelated fixed password. Shared history and
existing real credentials were not rewritten or rotated for synthetic fixtures.
The archived deployment probe also constructs its synthetic eight-character input
instead of embedding a fixed example; this is the same read-only policy check,
not a deployment change. GitGuardian's additional doc-script finding identified
that example value; no real server/account secret was present.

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
