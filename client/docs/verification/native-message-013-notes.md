# Native message UX notes for the 0.1.13 candidate

This is the client subtask record for `fix/native-stability-013`, not the final
candidate/release evidence. The targeted commands compiled version 0.1.12;
the parent owns the version bump, full matrices, service integration and release.

The composer stays enabled during Send, blocks duplicate Enter submission,
preserves Shift+Enter and restores focus synchronously on pointer Send. Workspace
snapshots do not overwrite unacknowledged keystrokes. A successful
`Update::Sent {user,epoch,scope,content}` strips the exact sent prefix and saves
only the new tail through the existing scoped Draft watch. Failed requests leave
the draft intact. The tested next HTTP bodies are exactly `First`, then `next`.
Completion never forces focus back after the user has selected another control.

The message row now has a compact five-icon toolbar, revealed by pointer hover or
keyboard focus in a reserved header band. Its dropdown contains Forward, Share,
Report, View source, Edit message, a separator and Delete. Thread/Forward/Share/Report
are disabled because the backend does not implement them. Source is a real read-only
text modal. Own-message edit uses the inline native editor with Save/Cancel;
permission failures retain both original message and edited input. Delete requires
confirmation before any API mutation; moderation keeps its reason/authorization flow.

The supported twelve-emoji server palette includes the complete heart variation
sequence. Reactions toggle the current user's record with existing POST/DELETE
routes, use a percent-encoded full Unicode path for removal, fetch canonical state
and retain realtime revision fencing. Badges show distinct-user counts and mine state.
Canonical event tests allow the existing authoritative read-state refresh and forbid
a redundant message-content fetch.

Attachment metadata and Download remain visible independently of the preview.
The preview controls collapse only the image/player body. Attachment width comes
from the timeline viewport so metadata and Download do not move when preview
constraints disappear. Matching download-id/status/progress/error properties expose
the parent media worker's real transfer state.

Parent-requested glue is included: production vault creation uses
`SystemVault::for_profile(namespace, root.clone())`; root `microphone-muted` is
separate from actual transmit `microphone-on`, and CallPanel receives both.

## Files

- `client/native/ui/app.slint`, `ui/message-actions.slint`, `ui/widgets.slint`.
- `client/native/rust/application.rs`, `presentation.rs`, `editor.rs`.
- `rust/main.rs` only adds the composer test-module declaration.
- `rust/composer_ui_tests.rs`, `message013_tests.rs`, `message_actions_ui_tests.rs`.
- `rust/ui019_tests.rs` migrates only the grouped-message action target test.
- Five original action SVGs and their provenance README.

## Retained failures and corrections

Original composer RED exited101 after actual key input was lost. Original toolbar
RED exited101 because the requested Reply control was absent. The initial API RED
exited101 for unconfirmed deletion, absent inline Edit and absent reaction toggle.

Intermediate failures were retained in local tool output: software focus getter/
caret harness assumptions; deferred Slint scope-change cancellation; header width
constrained by a zero-width state item; and preview constraints moving Download.
The final tests use actual received text, explicit editor session/scope tags and
inspected pointer/pixel screenshots. The original canonical-reaction assertion
wrongly disallowed legitimate read-state GETs; the corrected test verifies them
while ensuring no message content refetch occurs.

## Screenshots

`.tmp/native-message013/final-windows` contains five menu snapshots (Dark/Light/Navy plus640x480,
text125 and1280 variants), pointer/hidden/keyboard toolbars, inline edit failure,
reaction counts, and attachment preview/hidden/error. They are software renders of
synthetic fixtures, not screenshots of the user's host desktop.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:DISABLE_TELEMETRY='1'; $env:ORBITCHAT_GSTREAMER_SDK='I:\\orbi chat\\.tmp\\native-deps\\gstreamer'; $env:CARGO_TARGET_DIR='I:\\OrbitChat-BuildCache\\windows-native'; $env:ORBITCHAT_MESSAGE_ACTIONS_ARTIFACT_DIR='I:\\orbi chat\\.worktrees\\native-stability-013\\.tmp\\native-message013\\final-windows'; & client\\native\\scripts\\native-cargo.ps1 -CargoArguments @('test','-p','orbitchat','--bin','orbitchat','--','composer_ui_tests','message_actions_ui_tests','polish012_grouped_message_actions_have_separate_hit_targets','--nocapture','--test-threads=1')",
      "environment": "Windows x64, PowerShell, local Slint1.18.1 MinimalSoftwareWindow, Cargo target windows-native; compiled0.1.12",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/native-message013/final-windows",
      "reason": "Actual process exited0:14 passed,0 failed,0 ignored (4 composer,9 message/actions,1 grouped target regression)."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:DISABLE_TELEMETRY='1'; $env:ORBITCHAT_GSTREAMER_SDK='I:\\orbi chat\\.tmp\\native-deps\\gstreamer'; $env:CARGO_TARGET_DIR='I:\\OrbitChat-BuildCache\\windows-native'; & client\\native\\scripts\\native-cargo.ps1 -CargoArguments @('test','-p','orbitchat','--lib','message013_tests','--','--nocapture','--test-threads=1')",
      "environment": "Windows x64, PowerShell, local loopback Axum HTTP fixtures, MemoryVault; compiled0.1.12",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local tool process output,7 tests; parent final matrix captures process manifests",
      "reason": "Actual process exited0:7 passed,0 failed,0 ignored."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "rustfmt --edition 2024 --config skip_children=true --check client\\native\\rust\\application.rs client\\native\\rust\\presentation.rs client\\native\\rust\\editor.rs client\\native\\rust\\composer_ui_tests.rs client\\native\\rust\\message013_tests.rs client\\native\\rust\\message_actions_ui_tests.rs client\\native\\rust\\ui019_tests.rs client\\native\\rust\\main.rs",
      "environment": "Windows x64, local Rust formatter",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:DISABLE_TELEMETRY='1'; $env:ORBITCHAT_GSTREAMER_SDK='I:\\orbi chat\\.tmp\\native-deps\\gstreamer'; $env:CARGO_TARGET_DIR='I:\\OrbitChat-BuildCache\\windows-native'; & client\\native\\scripts\\native-cargo.ps1 -CargoArguments @('test','-p','orbitchat','--bin','orbitchat','composer_ui_tests::sending_does_not_disable_the_focused_editor_or_drop_the_next_key','--','--exact','--nocapture','--test-threads=1')",
      "environment": "Windows x64, original enabled=!busy composer, software renderer",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": ".tmp/native-message013/red and local tool output",
      "reason": "Expected regression reproduction, exit101: next key after Send was lost (First message instead of First message next draft)."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Inspect actual offscreen PNGs for toolbar pointer/keyboard/hidden, five popup variants, inline error, reaction count and attachment preview/hidden/error",
      "environment": "Slint software snapshots with synthetic fixture users/messages; no host window or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/native-message013/final-windows",
      "reason": "Actual PNGs were opened for visual inspection; labels/buttons and unavailable actions are visible."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN by this subtask: parent performs the full Arch/Docker source matrix",
      "environment": "Parent-owned Arch/Docker runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Parent candidate evidence report",
      "reason": "This subtask executed Windows-only targeted tests. Parent initially observed the same read-state fixture assertion failure; it was corrected after inspecting legitimate authoritative unread bookkeeping."
    }
  ],
  "limitations": [
    "These are local process results, not a CI-produced manifest. Hosted CI was not used for validation.",
    "No visible host GUI, microphone/camera/screen/audio/notifications, physical device or GPU acceptance was executed by this subtask.",
    "HTTP assertions use an owned loopback fixture, not deployed backend services or real authenticated accounts. Parent handles real service integration and full Windows/Arch source/release checks.",
    "Attachment UI tests verify actual callbacks, collapse and persistent status; authenticated transfer/save/cancel implementation belongs to the parent media worker and its tests.",
    "The real native client exposes three theme choices: Dark, Light and Navy. Five menu captures cover these choices plus window-size/text-scale variants.",
    "A successful send ACK removes only an exact submitted prefix. If the user edited that prefix, the entire edited draft is retained to avoid discarding input."
  ]
}
```
