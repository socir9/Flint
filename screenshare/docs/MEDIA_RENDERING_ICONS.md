# Media rendering, profile-cache lifetime and Windows icon

The real installed Windows app enlarged a 780×480 original movie to about 1570×970. The original local movie and its verified downloaded copy have matching SHA-256; upload and download did not reduce quality. Source detail cannot be recovered beyond that original.

Desktop now includes the filtered FemtoVG renderer, retains software availability, and caps default fit at native physical pixels. The 1:1 view accounts for window DPI; explicit photo zoom keeps original pixels. Actual account/chat photo and video were opened in the real compiled app. Private screenshots remain local.

Profile avatars previously shared the message-file map: retain_display removed their tempfiles as non-message attachments. Separate account-bound profile-file retention survives message pruning and is cleared on logout. The original regression failed before the change and passed after it; a real contact now displays its custom image.

Windows app/installer icon now derives from the existing sidebar SVG outline. The executable embeds ICO resources; existing verified Inno registration points DisplayIcon at the signed runtime, and only existing known shortcuts targeting that runtime are updated. No account, backend, schema, camera or microphone changes.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local headless, owned synthetic media, Windows SDK/Cargo cache",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "media-rendering-icons-evidence/actual-client-build-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local headless, owned synthetic media, Windows SDK/Cargo cache",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "media-rendering-icons-evidence/actual-client-build.json",
      "reason": "Initial shortcut migration compilation used an unsupported serde_json error conversion; corrected and build passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"repair_profile_reloads_keep_contact_and_dialog_file_alive\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local headless, owned synthetic media, Windows SDK/Cargo cache",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "media-rendering-icons-evidence/avatar-pruning-red.json",
      "reason": "Expected avatar-pruning regression before the fix."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"repair_\", \"--features\", \"synthetic-media-tests\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local headless, owned synthetic media, Windows SDK/Cargo cache",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "media-rendering-icons-evidence/media-avatar-fix-tests.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"windows_metadata\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local headless, owned synthetic media, Windows SDK/Cargo cache",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "media-rendering-icons-evidence/windows-icon-metadata-tests.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Launch installed 0.2.13; open the requested existing conversation and photo/video; launch the corrected real client on the same account; inspect photo fit and actual 1:1, native-size video playback and changed application icon. Save window screenshots in the user Pictures folder.",
      "environment": "Physical Windows desktop through computer-use, real native application and existing authorized account",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Private local screenshots C:/Users/scr/Pictures/flint-photo-before.png, flint-photo-after.png, flint-photo-original-after.png, flint-video-after.png; not committed or publicly uploaded."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare repair_ --features synthetic-media-tests -- --test-threads=1",
      "environment": "Existing Linux builder",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Pending release platform check",
      "reason": "Windows behavior verified first; Linux release/check follows."
    }
  ],
  "limitations": [
    "No GitHub CI. Windows real GUI/desktop allowed explicitly by the user for this task.",
    "Screenshots and original media stay private and are not committed. No messages sent to other accounts.",
    "Actual audio output occurred through normal video playback; no microphone or camera accessed.",
    "Permission microphone/Android UI checks are outside this task; release compile checks follow.",
    "Software renderer remains available; filtered GPU rendering requires a supported OpenGL context."
  ]
}
```
