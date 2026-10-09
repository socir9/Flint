# Historical Electron manual release validation checklist

This retired-client checklist is retained for traceability. For current Rust/Slint
acceptance use [native release operations](../client/docs/verification/rust-production-release.md)
and [platform testing](../client/PLATFORM_TESTING.md).

Use this only on disposable, representative Windows and Ubuntu machines with explicit permission.
Repository policy prohibits visible host GUI, real media, notification, audio, and display access
during automated agent work, so unchecked items are release blockers rather than inferred passes.
Record tester, UTC time, OS build, VM/device model, package version and SHA-256, server commit,
result, and redacted evidence for every run.

## Release-candidate entry criteria

- [ ] Repository is still private; candidate commit is on `integration`, not merged into `main`.
- [ ] Backend, client, integration, dependency, secret, and container scan gates passed for the
      exact commit. Any remaining critical/high CVE has an explicit authorized risk decision.
- [ ] Qualified legal review has resolved the MinIO Server/Client and Redis 8 paths described in
      `LICENSING_ARCHITECTURE.md`; `LICENSE` and all applicable third-party notices are present.
- [ ] Windows installer has a valid trusted Authenticode signature and timestamp. The signer and
      SHA-256 match the approved release record; no certificate material is in the repository.
- [ ] Production TLS/DNS, secret manager, ClamAV, LiveKit UDP/TURN, backup/restore, monitoring, and
      retention configuration passed the operator checklist.

## Windows x64 lifecycle

Run on a clean supported Windows VM as a standard user; use elevation only when the installer asks.

- [ ] Clean install: verify hash/signature, exercise SmartScreen/UAC publisher text, choose default
      and custom per-user locations, and confirm no unexpected bundle or network download occurs.
- [ ] First start: Start-menu and desktop shortcuts target the installed executable; one visible
      window starts; login, API/TLS failure, external-link handling, file dialog, and notification
      permission behavior are correct. No developer tools or remote-debugging port is exposed.
- [ ] Upgrade: install the previous approved signed version, create representative local settings
      and an authenticated session, install the candidate over it, and verify settings/session policy,
      shortcuts, single installed version, and rollback/error behavior. Repeat with the app running.
- [ ] Uninstall from Apps and Start-menu: app processes stop, shortcuts/registry uninstall entry and
      program files are removed, and the uninstaller offers or documents user-data retention clearly.
- [ ] Clean reinstall after uninstall works. Record any intentionally retained user data and prove
      that credentials/tokens are removed when the user selects a full cleanup.
- [ ] Repeat clean install, upgrade, uninstall, and reinstall on the oldest and newest supported
      Windows builds and on a standard non-administrator account.

## Ubuntu amd64 lifecycle

Run on clean Ubuntu 24.04 X11 and Wayland VMs with the Chromium sandbox enabled. Never add
`--no-sandbox` to make a release check pass.

- [ ] Verify AppImage/deb hashes; inspect deb metadata, desktop entry, icons, ownership, setuid
      sandbox mode, ASAR, LICENSE, and THIRD_PARTY_NOTICES.
- [ ] Clean-install the deb with `apt`; launch from the application menu and `/usr/bin/orbitchat`;
      confirm one window, correct icon/category, TLS/API errors, external links, and notifications.
- [ ] Run the AppImage without extraction or FUSE workarounds on the supported VM and verify the
      same startup/security behavior.
- [ ] Upgrade from the previous approved deb with representative local settings/session state;
      verify package-manager output, preserved/rotated state as designed, and a single installed copy.
- [ ] Remove and purge the deb; verify binaries, desktop entries, icons, package metadata, and
      processes are removed. Document intentional per-user state, then delete it and clean-install.
- [ ] Repeat deb/AppImage launch on X11 and Wayland. Confirm the sandbox remains active and portal,
      keyring, file dialog, notification, and screen-share behavior matches documented support.

## Accessibility and visual review

- [ ] Keyboard-only traversal covers auth, friends, conversations, communities, composer, upload,
      call controls, settings, dialogs, popovers, menus, and errors with visible focus and restoration.
- [ ] NVDA on Windows and Orca on Ubuntu announce landmarks, names, states, errors, connection
      changes, message updates, upload/record progress, mute/deafen/camera/screen-share state, and
      dialogs without duplicate or missing announcements.
- [ ] Windows High Contrast and Ubuntu high-contrast themes retain focus, text, controls, status,
      disabled/error states, and non-color cues. Test 200% text/UI scaling and 720 px minimum width.
- [ ] Reduced motion follows OS and in-app settings; zoom, long/unbroken content, localization-like
      expansion, empty/loading/offline/reconnect/error states, and light/dark themes remain usable.

## Real media and two-user validation

Use two real user accounts on separate machines/networks plus a denied third account. Never label
synthetic fixtures as this evidence.

- [ ] Alice and Bob exchange direct/community messages, edits, deletes, replies, reactions, typing,
      unread state, reconnect/replay, attachment upload/download, and logout/session revocation.
- [ ] Alice and Bob join a real LiveKit voice/video room; Charlie is denied. Verify minimal grants,
      mute/deafen/camera, device switch/disconnect, remote tracks, reconnect, leave, and cleanup.
- [ ] Microphone and camera allow/deny prompts, meters/previews, unplug/replug, default-device change,
      busy device, and permission revocation produce truthful recoverable states.
- [ ] Screen/window sharing publishes correct nonblank dimensions/colors, source switch, stop, app
      close, and reconnect. Windows system audio is claimed only when a real audio track is received;
      Ubuntu clearly remains video-only.
- [ ] Voice recording covers record, maximum duration, cancel, preview, upload, receive, play,
      keyboard/screen-reader controls, denied permission, device loss, and malformed/blocked content.

## Reliability and performance evidence

- [ ] Measure cold time to usable login, warm restart, idle/active memory and CPU, long-history
      scrolling/insertion, channel switching, sustained two-user session, upload throughput, message
      latency, media join/track latency, and screen-share transition on agreed reference VMs.
- [ ] Exercise loss/recovery of API, PostgreSQL, ephemeral store, object storage, scanner, LiveKit,
      DNS, TLS, and Internet; confirm fail-closed security boundaries and truthful status/error recovery.
- [ ] Run backup/restore and object/database consistency checks on disposable production-like data.

The release manager must link every checked item to evidence and list every waiver with owner,
scope, expiry, and approval. Do not merge `integration` into `main` or publish while a required item
is unchecked or an unresolved blocker lacks explicit authorization.
