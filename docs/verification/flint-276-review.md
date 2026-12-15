## Summary

Include the chat, Meetings and Wayland changes from #276 and the monitor selection and pacing from #275. Preserve the license changes already on main. The review follow-up checks the active connector, releases discarded GPU buffers, waits up to one second for asynchronous import and exercises SHM fallback decisions. Rows report invalidated heights again and the animated viewport stays within bounds. The seek harness now applies the emitted value as an actual playback controller would.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test live_volume --test chat-hover --test chat-history-scroll --test ui_layout --no-fail-fast","environment":"Windows MSVC, headless Slint","result":"PASS","source":"self-reported","artifact":"windows-review.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --test live_volume --test chat-hover --test chat-history-scroll --test ui_layout --no-fail-fast","environment":"Arch container, headless Slint and FFmpeg","result":"PASS","source":"self-reported","artifact":"linux-review.json"}
  ],
  "limitations": ["Original Windows and Linux CI failed at live_volume.rs:91 on 93a5559e, https://github.com/socir9/Flint/actions/runs/49421193431. Local reruns after the corrections exited 0 with 22 and 154 tests passed respectively, 9 opt-in Linux tests ignored. Receipts in E:/Temp/flint-120-050/checks. No physical Wayland session. No backend migration. Keep the 0.2.49 feed until the next signed release."]
}
```
