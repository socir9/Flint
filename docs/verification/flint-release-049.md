## Summary

Linux now selects a single monitor at the desktop origin when there is no saved preference. If that output is absent, it uses the first output in screen order. A previous empty preference cannot distinguish a default from an explicit choice of both displays. Select All monitors once to persist that choice.

On Wayland, limit screencopy requests before compositor readback. Keep wf-recorder for unsupported formats or transforms. Stop combined capture when an input ends. Prepare desktop 0.2.49.

## Test Evidence

Local capture code tested on a7836769 before the version bump. The integration base 14d6ee37 has identical desktop source files. All media was synthetic. The isolated compositor advertised 144 and 60 Hz. In the 30, 24 and 120 frame cases, the client requested 30, 24 and 120 copies from the selected output only. The combined 60 frame case requested 60 from each. Cancellation completed with a stalled compositor.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --manifest-path /current/Cargo.toml --offline --locked -p screenshare --lib --bin screenshare -- wayland_direct:: capture_sources:: devices::tests:: rtc::capture_start_tests","environment":"Arch Linux container, headless, FFmpeg","result":"PASS","source":"self-reported","artifact":"artifacts/linux-mixed-refresh-20261214/linux-wayland.json"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- capture_sources:: devices::tests:: rtc::capture_start_tests","environment":"Windows MSVC, headless","result":"PASS","source":"self-reported","artifact":"artifacts/linux-mixed-refresh-20261214/windows-shared.json"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"bash /out/fixture/check.sh","environment":"Isolated libwayland-server fixture with a PATH-based command launcher and FFmpeg","result":"PASS","source":"self-reported","artifact":"artifacts/linux-mixed-refresh-20261214/linux-mock-final.json"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"Compare desktop and game frame pacing before, during and after sharing on a 144 Hz and 60 Hz pair.","environment":"Physical Wayland desktop","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"No physical dual-monitor Wayland session was available."}
  ],
  "limitations": ["The default-selection regression originally returned two outputs. Local setup failures from a missing manifest path and an isolated fixture import are retained in the local report. Both were corrected. Hosted CI was not run when this report was written."]
}
```

## Contract/coordination updates

No server, Android or signing trust changes. Only the Linux device preference now distinguishes explicit all-monitor selection.

## Acceptance criteria and remaining limitations

The default selects one output. A specific selection never expands to both. The tests verify copy counts and image content. Physical frame pacing still needs verification. Keep the 0.2.48 signed desktop manifest and packages available for rollback.
