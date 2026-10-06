# Windows native installer local validation

This report distinguishes development evidence from final frozen-source release
acceptance. Development source remains uncommitted; genuine signed N0/N1 Setup
installation/reinstallation/upgrade, all installed updater cases and local Arch
regression passed. Final frozen-source release acceptance remains required.
Hosted CI is NOT USED AS VALIDATION SOURCE. Production server 192.168.1.16,
backend, database, Caddy and live updater feed remain unchanged.

The genuine development Setup uses the newly built private Rust/Slint payload,
not the old compiler-smoke ZIP. Its first controlled `/DIR` installation passed
silent setup, HKCU Installed Apps/Start Menu identity, OS verification of installed
application/helper/uninstaller, actual headless Slint, synthetic media and silent
uninstall with complete managed runtime/registration/shortcut removal.

An existing host installation and Desktop shortcut prevented the initial clean
namespace probe. Its files were preserved. The exact Desktop shortcut was moved
to an external recovery checkpoint for the N0 test and restored byte-for-byte
after uninstall. The subsequent full lifecycle uses a fresh per-user Programs
acceptance root. Existing host application files and user profiles are not test
cleanup targets.

Full development Windows lifecycle passed 38 child processes with expected
negative codes distinguished. Setup N0, optional Desktop/Start Menu and HKCU,
1468 payload-file hashes, native UI/media, unknown-file/changed-app/locked-file
uninstall rejection, retained namespace rejection, uninstall/reinstall and Setup
N1 upgrade passed. Profiles were preserved. Successful uninstall now waits for
the exact parent lock to become idle: its launcher can exit before the temporary
uninstaller finishes. Actual Windows lock regressions passed.

The current local Arch matrix and controlled Compose integration exited 0.
Evidence includes actual pacman install/start/rollback/recovery/uninstall,
offscreen WGPU CPU rendering, two Rust accounts, HTTP/WebSocket/private uploads,
voice playback and LiveKit receiver assertions: 151200 PCM samples and 61 RGBA
frames with 61 distinct decoded frame hashes. These are local synthetic fixtures.

Installed Windows updater development acceptance passed all 16 cases: valid,
tampered artifact, bad hash/signature, feed down, incomplete staging, helper
failure, restart failure, locked files, interruption, unsigned package, wrong
certificate, tampered executable, wrong metadata key, stale and replayed manifest.
The real private Ed25519 provider signed local metadata over anonymous pipes;
Windows application/helper/AuthentiCode checks used the existing MainA identity.
Every case uninstalled its current runtime and preserved the actual owned profile,
shortcut and signed-uninstaller identity. All 41 child commands exited 0. The
valid case reached actual N1 Slint readiness/restart; rollback cases restored N0.
The external original Desktop recovery checkpoint is restored with its original
SHA256 after the complete controller exited 0.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"pwsh -NoProfile -Command \"& ./scripts/native-cargo.ps1 -CargoArguments @('check','--workspace','--locked')\"","environment":"Local Windows; existing Rust/GStreamer SDK; shared native target; DISABLE_TELEMETRY=1","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-check.log","reason":"Child exited 0."},
    {"platform":"Windows","kind":"automated","area":"client","command":"./scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked')","environment":"Local Windows; existing SDK/native target","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-rust-tests.log","reason":"Child exited 0; 135 passed, 5 ignored. Ignored checks are not promoted to PASS."},
    {"platform":"Windows","kind":"automated","area":"client","command":"./scripts/native-cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings')","environment":"Local Windows; existing SDK/native target","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-clippy-final-source.log","reason":"Child exited 0 after reviewed source corrections."},
    {"platform":"Windows","kind":"automated","area":"client","command":"python -m unittest discover -s scripts -p 'test_*.py'","environment":"Local Windows; CARGO_TARGET_DIR points to existing native target","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-review-final-python.log","reason":"Child exited 0; 33 passed, 2 Linux guest tests skipped."},
    {"platform":"Windows","kind":"automated","area":"client","command":"node --test native/scripts/windows-signing-contract.test.mjs","environment":"Local Windows Node; retained development dependencies installed with npm ci --ignore-scripts","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-signing-contract.log","reason":"7 passed, zero skipped; actual inline PowerShell parsing/provenance checks executed locally."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"python artifacts/installer-development-first-probe.py","environment":"Local Windows; real MainA-signed Setup0; owned /DIR; /VERYSILENT /SUPPRESSMSGBOXES; clean package runtime PATH","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-first-install-20261006/manifest.json","reason":"Nine child processes exited 0, including setup, native startup/media, exact-policy signature verification and uninstall; registry/shortcut/runtime checks completed."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"python scripts/verify-windows-installer.py --setup artifacts/installer-development-setup-0.1.0-20261006-guarded/OrbitChat-Setup-0.1.0-x86_64.exe --next-setup artifacts/installer-development-setup-0.1.1-20261006-guarded/OrbitChat-Setup-0.1.1-x86_64.exe --public-trust I:/orbi chat/.worktrees/integration-current/client/native/artifacts/delivery-20261006-integration-21bb4f9/public-trust-deployment.json --authority-tool I:/orbi chat/.worktrees/slint-rust-client/client/native/target/debug/orbitchat-release.exe --install-root C:/Users/scr/AppData/Local/Programs/OrbitChat-InstallerAcceptance-20261006-v3 --output artifacts/installer-development-real-lifecycle-20261006-v3","environment":"Local controlled private Windows; headless diagnostics; exact Desktop backup/restore outside repository","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-real-lifecycle-20261006-v3/manifest.json","reason":"38 processes with expected negatives distinguished; payload/signature/UI/media/registry/shortcuts/profile and setup upgrade assertions passed. Development source only."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"python scripts/actual-update-e2e.py windows --series installer-development-installed-updater-20261006-v3 --profile release --private-policy I:/orbi chat/.worktrees/integration-current/client/native/artifacts/delivery-20261006-integration-21bb4f9/public-trust-deployment.json --prebuilt-series installer-development-windows-prepare-20261006-v2 --companion-series installer-development-arch-prepare-20261006 --installed-setup artifacts/installer-development-setup-0.1.0-20261006-guarded/OrbitChat-Setup-0.1.0-x86_64.exe --installer-feed-isolation --cases valid,tampered-artifact,bad-hash,bad-signature,feed-down,incomplete-stage,helper-failure,restart-failure,locked-files,interruption,unsigned-package,wrong-certificate,tampered-executable,wrong-metadata-key,stale-manifest,replayed-manifest","environment":"Local controlled private Windows; real DPAPI provider path passed by environment; anonymous key pipes; HTTPS Ghostdrive TLS/SNI transported only to loopback48443","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-installed-updater-20261006-v3/manifest.json","reason":"All 16 cases and 41 commands exited 0 with current-marker uninstall, profile and installer-identity preservation. Development source only."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"Final clean committed-source release/package/Setup and complete installed N/N+1 repeat","environment":"Local Windows and controlled Arch guest","result":"NOT RUN","source":"self-reported","artifact":"Final SHA-derived artifacts and external release receipt required","reason":"This tracked development evidence is frozen before final SHA execution; final receipt must record actual child exits and exact PR HEAD without editing tested source."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker run --rm --mount type=bind,source=I:\\orbi chat\\.worktrees\\windows-native-installer,target=/workspace,readonly -w /workspace/client/native -e DISABLE_TELEMETRY=1 orbitchat-slint-arch python -m unittest discover -s scripts -p test_*.py","environment":"Owned local headless Arch Docker guest","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-linux-python.log","reason":"Child exited 0; 27 passed, 8 Windows-only tests skipped."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker run --rm --mount type=bind,source=I:\\orbi chat\\.worktrees\\windows-native-installer,target=/workspace --mount type=volume,source=orbitchat-rust-ci-cargo-pr121-20261004,target=/cargo -e CARGO_HOME=/cargo -e DISABLE_TELEMETRY=1 -e ORBITCHAT_SOURCE_SHA=21bb4f913254b12b8f493afed7d1ef65c1bfc54d -w /workspace/client/native orbitchat-slint-arch python scripts/audit-dependencies.py --output artifacts/installer-development-dependency-audit","environment":"Local Arch Docker; actual RustSec/npm advisory processes; unfiltered Cargo.lock and retained tool locks","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-dependency-audit/manifest.json","reason":"All three audit child processes and report validation exited 0; no advisory suppression."},
    {"platform":"Linux","kind":"automated","area":"client","command":"python client/native/scripts/run-arch-ci.py","environment":"Owned local Arch Docker; native target/Cargo volumes; isolated desktop and Compose fixture","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/installer-development-arch-matrix.log; artifacts/arch-verification.json; artifacts/evidence; backend-ci/af265b0d3e","reason":"Exit 0: Rust fmt/check/test/all-features clippy, package/install/start/uninstall, synthetic media, offscreen WGPU CPU and actual pacman rollback/recovery; controlled API/realtime/LiveKit receiver integration also exited 0."}
  ],
  "limitations": ["Development source and prepared packages are not the final tested PR HEAD; final receipt must bind the exact committed source and repeats.","Initial Windows Python run lacked CARGO_TARGET_DIR; three signing tests failed before environment correction. Receipt-snapshot/export regressions failed before implementation. All historical logs are retained.","Windows-host audit lacked cargo-audit; a direct Docker cargo-audit invocation used the wrong existing advisory-db root; canonical Docker audit passed with its repository subdirectory.","First clean installer probe refused an existing operator Desktop shortcut before any installation. Original bytes were preserved/restored; legacy application files never became cleanup targets.","A concurrently changed template rejected Setup1 provenance; that failed directory has no valid payload receipt and is not qualified. A fresh guarded Setup1 build passed. Failed development v2 reinstall raced uninstaller lock release; actual lock-quiescence regression and v3 full repeat passed.","Unsigned/tampered/wrong-publisher Setup negatives verify release authority; those untrusted installers are not executed.","Interactive wizard appearance/cancellation and missing trust on a second Windows profile are not executed by headless acceptance.","Hosted CI is not used for validation; no dispatch, rerun, artifact deletion or production change."]
}
```
