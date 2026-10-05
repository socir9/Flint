# Native Arch restart context

The privileged package helper previously retained its own `HOME` and XDG/session
environment after `setpriv` changed UID/GID. A restarted application could select
`/root` instead of its original profile and fail startup or lose its desktop bus.

Before the owner exits, the helper now authenticates its UID and process generation,
then runs the trusted context reader as that UID. The reader checks the owner's
executable and exports only bounded, validated XDG data/config/cache/state/runtime,
local DISPLAY/XAUTHORITY/Wayland/session-bus, locale and existing application-origin
settings. Unselected environment bytes are erased and never logged. NSS supplies
HOME, login and primary GID; arbitrary PATH, LD variables and privileged helper
environment are not propagated.

The selected context is sealed in root-owned mode-600 `restart-context.json` inside
the existing private transaction. Normal startup, rollback and interrupted recovery
reuse that record. `setpriv` receives a cleared environment and fixed system PATH;
the application starts after the UID/GID drop. Readiness binds the nonce, actual
process UID/GID, version/trust and exact `profile::current()` directory. Elevated
lifecycle health performs package identity checks; actual UI startup runs as the user.

The Arch acceptance fixture now selects the profile through normal `profile::current()`
under its dedicated guest user's HOME/XDG directories and preserves an independent
owned session bus. Its control/evidence directory does not select the profile.
Only a context hash, key names, synthetic ownership and equality assertions are copied
to artifacts; the protected context itself is retained only in its transaction.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked -p orbitchat-update --lib real_user_restart -- --ignored --nocapture","environment":"Fresh owned Arch Docker guest; ORBITCHAT_ISOLATED_UPDATER=1; dedicated synthetic user; no host GUI/devices/session mounts","result":"PASS","source":"self-reported","artifact":"client/native/artifacts/update-context-20261005/linux-context-regression.json; launcher-local process exit 0; 1 test passed; old UID/GID-dropped process reproduced HOME=/root, sanitized process used NSS home/named profile; owned local socket/XAUTH/session context round-trip and same-UID PID reader passed","reason":"Outer machine receipt identifies the Windows Docker launcher; the executed guest test is Linux. This is local process evidence, not hosted CI or host desktop acceptance"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked -p orbitchat-update --lib real_user_restart -- --ignored --nocapture","environment":"Earlier root-reader attempt in the same default-capability owned guest","result":"FAIL","source":"self-reported","artifact":"Local process exit 1; root could not inspect another UID's /proc/exe under Docker's normal capability boundary","reason":"Replaced root inspection with the trusted reader running as authenticated UID; no capabilities or sandbox rules were bypassed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo clippy --locked -p orbitchat -p orbitchat-update --all-targets -- -D warnings","environment":"Owned Arch Docker guest, clang, debug0/incremental0","result":"PASS","source":"self-reported","artifact":"Local tool process exit 0; 33.15s; prior collapsible_if failure corrected with a let-chain"},
    {"platform":"Windows","kind":"automated","area":"client","command":"scripts/native-cargo.ps1 -CargoArguments @('check','--workspace','--locked')","environment":"Native Windows with official dependency SDK, debug0/incremental0","result":"PASS","source":"self-reported","artifact":"Local tool process exit 0; 18.84s"}
  ],
  "limitations": ["Final actual updater outcomes are recorded in updater-final-windows/updater-final-arch manifests; six clean-source matrix receipts are under production-final-20261005. Planned commands are not PASS.", "No host GUI, hardware, real user session or production signing credential was used.", "Context validation supports owned nonredirected local directories, authority files and session sockets; unsupported or changed context fails closed."]
}
```
