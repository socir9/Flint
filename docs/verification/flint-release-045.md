## Flint 0.2.45

Remove the dedicated desktop paste button and Android paste menu entry while keeping keyboard image paste. Restore the original composer width.

One explicit Update now action checks the latest release, downloads and verifies the package and starts installation. Desktop can join a background check. Background checking alone cannot authorize restart. Retain active call and transfer checks before installation and at handoff. Android keeps system permission and package installer confirmation.

## Test Evidence

Base b5f94c3d with the client changes before version bump. Seven Windows updater and chat tests plus the headless workflow fixture passed. The emulator rerun passed ten cases.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover --no-fail-fast -- updates::tests message_and_file_content_activate_the_whole_row desktop_selection_copies_message_text_in_conversation_order",
      "environment": "Windows MSVC, headless software renderer, fixture updater",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "final-check.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example updates-preview",
      "environment": "Windows MSVC, headless software renderer, fixture updater",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "update-click.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.IncomingShareTest,dev.flint.FlintUiTest#composerControlsStayCenteredWithAccessibleTouchTargets,dev.flint.FlintUiTest#draftPhotoShowsLocalThumbnailInsteadOfFilename,dev.flint.FlintUiTest#importingInAnotherConversationKeepsThisComposerUsable dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Android 36 headless emulator, fake clipboard and installer",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "shortcuts-emu.txt and shortcuts-emu3.txt",
      "reason": "First menu assertion after paste failed. Moved the menu assertion before paste. A subsequent run failed the existing composer alignment assertion."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.IncomingShareTest,dev.flint.FlintUiTest#composerControlsStayCenteredWithAccessibleTouchTargets,dev.flint.FlintUiTest#draftPhotoShowsLocalThumbnailInsteadOfFilename,dev.flint.FlintUiTest#importingInAnotherConversationKeepsThisComposerUsable dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Android 36 headless emulator, same APK as preceding alignment failure",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "shortcuts-emu4.txt, 10 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example updates-preview",
      "environment": "Arch Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "None",
      "reason": "The one-click workflow fixture ran on Windows. The separate Linux package gate follows merge."
    }
  ],
  "limitations": [
    "No real installation or physical device test. The emulator alignment failure was intermittent. The initial Android test compile needed an experimental API opt-in, corrected before the emulator runs.",
    "Hosted checks pending at submission. Final packaging and HTTPS readback after merge."
  ]
}
```

## Contracts

No API or production signing policy changes. Desktop and Android advance from 0.2.44 to 0.2.45.
