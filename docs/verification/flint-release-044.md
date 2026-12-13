## Flint 0.2.44

- Paste clipboard images into the current draft with a desktop button, Ctrl+V or Shift+Insert. Preserve ordinary text paste. Windows reads PNG and DIB, Linux requests PNG, JPEG or WebP. No file paths or URLs from clipboard text are opened.
- Add Paste image under + on Android, accept images from compatible keyboards, respect draft limits and keep the caption. Only Send publishes the draft.
- Use clipboard-win from the existing lockfile. Arch packages now require wl-clipboard and xclip. No backend or API changes.

## Test Evidence

Base 9421a7c9 plus client changes. Desktop tests before version-only bump. Five Windows checks passed on retry.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover --no-fail-fast -- clipboard_image clipboard_photo paste:: message_and_file_content_activate_the_whole_row desktop_selection_copies_message_text_in_conversation_order",
      "environment": "MSVC and Slint software renderer, 3 build jobs",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "paste-win.log",
      "reason": "LLVM ran out of memory while compiling tests. Retried with one job."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover --no-fail-fast -- clipboard_image clipboard_photo paste:: message_and_file_content_activate_the_whole_row desktop_selection_copies_message_text_in_conversation_order",
      "environment": "MSVC and Slint software renderer, 1 build jobs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "paste-win2.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline -j2 -- --test-threads=1",
      "environment": "Isolated Arch harness importing screenshare/src/chat/paste.rs with mock wl-paste and xclip",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-clipboard.log, 3 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "gradle --offline --max-workers=2 -PflintLocalStack=true -PflintLocalApi=http://127.0.0.1:39137/api/v1/ :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest",
      "environment": "Gradle 8.11.1 Android debug",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-final.log, android.csv, 45 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.IncomingShareTest,dev.flint.FlintUiTest#composerControlsStayCenteredWithAccessibleTouchTargets,dev.flint.FlintUiTest#draftPhotoShowsLocalThumbnailInsteadOfFilename,dev.flint.FlintUiTest#importingInAnotherConversationKeepsThisComposerUsable dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Headless Android 36 emulator, fake clipboard and generated MediaStore image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "paste-emu.txt, 9 passed"
    }
  ],
  "limitations": [
    "Generated images and simulated clipboard providers only. No user clipboard, physical Android keyboard or public chat used. Linux harness tests the paste module. Release builds and feed checks follow merge."
  ]
}
```
