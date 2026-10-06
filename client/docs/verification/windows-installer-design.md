# Windows native installer design

Spec: operator attachment `3eb751e2-e158-4e5a-9762-12448c22751f`, 2026-10-06.
Base: integration21bb4f9; existing signed Rust/Slint runtime ZIP is the payload.

Use one pinned Inno Setup compiler. Stable per-user AppId and installation root
`%LOCALAPPDATA%/Programs/OrbitChat`. Place the complete managed native payload in
`runtime/`; place signed Inno uninstaller/logs outside that directory. Existing
updater swaps only runtime and its existing strict namespace remains intact.
Start Menu/optional Desktop shortcuts target runtime/orbitchat.exe, AUMID
OrbitChat.Native. User profiles remain in existing orbitchat-native AppData paths.

Reuse canonical CNG/OS verification for app/helper and extend explicit installer
signing purposes for Setup/uninstaller only. No automatic trust bootstrap: before
install, native signed helper verifies exact private certificate trust and setup
signature. Missing trust displays public CER/subject/thumbprint instructions.

Installer/uninstaller coordinate with the existing parent .orbitchat-install.lock.
Use native marker validation and strictly owned-file removal for current runtime,
including files from N+1. Reject links/traversal/unknown namespace and preserve
all user data. Only exact installation-owned processes may be stopped. Standard
Restart Manager closes setup-owned resources; no name-wide process termination.

Keep canonical updater feed distributions ZIP/pacman, never replace them with
Setup.exe. Server192.168.1.16, Caddy, DB and live feed remain unchanged. Operator
approved isolated Windows HTTPS N/N+1 test using ghostdrive.zapto.org and genuine
private signatures. DNS/TLS isolation must be confined to the test environment;
no production signature/hash downgrade or runtime feed/key override.

Execution: native lifecycle/ownership checks; Inno/build/signing integration;
actual silent install/start/uninstall/reinstall/installer upgrade and installed
updater/rollback; security negatives/regressions; independent review; freeze
tested commit; push/new PR integration/expected-head merge. Final artifact and
source/payload receipts are separate, truthful, local-process evidence.
