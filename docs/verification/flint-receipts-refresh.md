## Summary

Pin sent, delivered and read receipts to the right of the chat viewport. Keep the 15 px marker clear of the scrollbar and shift the hover menu left when the two would overlap.

On Linux, prefer a linear XRGB DMA-BUF on compatible Wayland outputs so the capture worker can read pixels after the compositor signals readiness. Retain shared memory and wf-recorder fallbacks. Limit combined frames to the requested stream rate when 144 Hz and 60 Hz timestamps differ.

Keep the current message in place as previews load. Publish the mounted rows' heights and scroll correction together, preserving any wheel movement. In Meetings a compact phone button shows the connected peer even when another chat is selected. It returns to the call without starting a new one.

## Test Evidence

Initial checks on 58f42b9 against integration 3aa2384 on Arch Linux with telemetry disabled. The library and three UI suites passed 151 tests. Of nine opt-in tests, the synthetic GPU test passed separately. The other eight require unrelated audio, encoder or network fixtures. The isolated compositor advertised 143.981 Hz and 60 Hz. Each case checked 15 frames of synthetic image data through FFmpeg. Single and combined capture used GPU buffers. Import rejection, failed copy, unsupported modifier and protocol v1 used shared memory. Local receipts are under /tmp/flint-refresh-1215. All PASS entries exited 0.

Desktop follow-up on 58f42b9, with local receipts in /tmp/flint-chat-1215. The frame test introduces a landscape preview during a 72 px scroll, then evicts it. The comparison uses the history controller and layout from 58f42b9. With that controller the reference row moved from y=282 to y=147 in a single 8 ms step. The new controller keeps each step within 23 px and finishes within 1 px of the requested destination. The 10,000-row check runs separately. The test conversation is synthetic.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --test chat-hover --test chat-history-scroll --test ui_layout --no-fail-fast","environment":"Arch Linux x86_64, headless Slint and FFmpeg","result":"PASS","source":"self-reported","artifact":"desktop.json"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"1. Inspect the 720 x 560 compact row renders for alignments 0 and 2. 2. Check the magenta test marker stays entirely inside the row, beside the menu and clear of the scrollbar.","environment":"Slint software renderer, synthetic avatar","result":"PASS","source":"self-reported","artifact":"ui/receipt-720-0-true.png and ui/receipt-720-2-true.png"},
    {"platform":"Linux","kind":"automated","area":"client","command":"FLINT_TEST_CONNECTOR=DP-3 $CARGO_TARGET_DIR/debug/build/screenshare/38d5b083825f5c05/out/screenshare-38d5b083825f5c05 --ignored linear_gpu_buffer_roundtrips_synthetic_pixels","environment":"Intel render node, 1918 x 1080 generated pattern","result":"PASS","source":"self-reported","artifact":"gpu-roundtrip.json"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"bash /tmp/flint-refresh-1215/probe.sh","environment":"Local isolated libwayland-server fixture, GBM and FFmpeg, six scenarios","result":"PASS","source":"self-reported","artifact":"wayland-mock.json"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"1. Measure local frame times on a 144 Hz display with a second 60 Hz monitor connected. 2. Compare before, during and after sharing one and both monitors.","environment":"Live Wayland desktop","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Headless synthetic tests only. No host screen capture."},
    {"platform":"Windows","kind":"automated","area":"visual","command":"cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover --test chat-history-scroll --test ui_layout","environment":"Windows MSVC","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Linux workspace only."},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale --test chat-history-scroll --no-fail-fast","environment":"Arch Linux x86_64, Slint software renderer","result":"PASS","source":"self-reported","artifact":"scroll.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover --test call-feedback --test thumbnail_viewport --test settings_scroll --no-fail-fast","environment":"Arch Linux x86_64, Slint software renderer","result":"PASS","source":"self-reported","artifact":"meetings.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale --test chat-hover --test ui_layout --no-fail-fast","environment":"Arch Linux x86_64, Slint software renderer","result":"FAIL","source":"self-reported","artifact":"final-chat.json","reason":"Intermediate check inferred one photo height from the total history including newly measured rows. Replaced with explicit 330 px and 204 px row checks. All 14 chat-hover and 3 ui_layout tests passed in this run."},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test local_scroll_before -- a_late_photo_preserves_the_visible_row_through_every_scroll_frame","environment":"Arch Linux x86_64, Slint software renderer","result":"FAIL","source":"self-reported","artifact":"before-chat.json","reason":"Expected regression with the previous history controller. The same test passes with the fix."},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale --test chat-history-scroll --no-fail-fast","environment":"Arch Linux x86_64, Slint software renderer","result":"PASS","source":"self-reported","artifact":"history-verified.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"FLINT_HISTORY_BENCH_ROWS=10000 $CARGO_TARGET_DIR/debug/build/screenshare/22435e5d8518ad00/out/chat_history_scale-22435e5d8518ad00 --ignored measure_desktop_history_scale --nocapture","environment":"Arch Linux x86_64, Slint software renderer","result":"PASS","source":"self-reported","artifact":"scale-10000.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale --test chat-hover --test ui_layout --no-fail-fast","environment":"Arch Linux x86_64, Slint software renderer","result":"PASS","source":"self-reported","artifact":"desktop-final.json"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"1. Open the two synthetic Meetings renders. 2. Verify that Mika is selected while the pinned phone button reads Noah and leaves both search and shared files visible.","environment":"Slint software renderer at 720 and 1000 px","result":"PASS","source":"self-reported","artifact":"ui/meetings-720.png and ui/meetings-1000.png"}
  ],
  "limitations": ["Physical frame pacing during a live share remains unverified. No host GUI, audio or screen capture was used. Synthetic fixtures, screenshots and command receipts are local. Windows and live calls were not tested locally. Hosted checks on the follow-up commit had not run at the time of writing."]
}
```

## Contract/coordination updates

Linux builds use libgbm-dev on Ubuntu. No server, protocol, settings or release changes.

## Acceptance criteria and remaining limitations

The marker remains visible in both tested viewport sizes. Single-output sharing only requests the chosen display. The mixed-clock regression produces 60 frames for one second at 60 fps. Physical frame pacing still needs verification. Both desktop jobs on the [base commit](https://github.com/socir9/Flint/actions/runs/49384295283) failed in the unrelated live_volume test at line 91. Both desktop jobs on the [first PR commit](https://github.com/socir9/Flint/actions/runs/49417448667) also failed at the same live_volume assertion.
