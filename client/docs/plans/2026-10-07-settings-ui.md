# Native settings and desktop layout

User-requested design: Discord-like organization with original OrbitChat styling;
full-page settings with section navigation instead of the generic button modal.
Keep the existing Rust/Slint app and backend contracts.

## Implementation

- [x] Uninstall both local Windows applications with their registered uninstallers;
  preserve profiles and historical release packages. Remove owned leftover shortcuts.
- [x] Root: redesign the home/chat hierarchy, navigation and form controls. Add a
  settings page for account/profile, voice/video, screen share, connection,
  notifications, appearance and updates. Persist real selected values.
- [x] Media worker: own preferences.rs, media/** and media_presentation.rs. Connect
  actual device models, local mic test, application-owned PCM input/output gain,
  codec/bitrate, actual video scaling/framerate and local connection-quality events.
- [x] Root: registration shows minimum 12 characters / no username; map known
  validation failures to safe actionable text without displaying arbitrary server data.
- [x] Root: preserve keyboard/PTT/modal/updater guards for the full-page route.
- [x] Inspect actual headless Slint renders at desktop and compact sizes while
  implementing. Do not access host microphones/cameras/screens/audio/notifications.
- [x] At the end only: run applicable Rust/Slint/media/API checks on local Windows
  and controlled Arch Docker. Add meaningful coverage for the new setting behavior,
  persistence, mute/teardown and unsupported devices/codecs. No hosted CI validation.
- [x] Independent source review and final evidence.
- Deliver the reviewed branch as a draft PR to integration; no merge or live release.

No intermediate code test loops: the user explicitly requested final-only testing.
Compilation needed to render Slint previews is allowed. New published releases,
server changes and automatic local reinstall are outside this request.

## Behavior

Device selection uses actual device IDs. The settings page itself never starts
capture; local mic test is explicit and stops when settings closes. Gain and
receive quality apply live; encoder quality/codec/bitrate changes apply to the next
publication. Wayland retains its consent picker. Show unavailable state accurately.
Do not expose a setting that only changes a label without changing runtime behavior.
