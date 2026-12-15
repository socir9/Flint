## Summary

Desktop 0.2.50 limits screen capture before reading each frame, skips missed ticks and prevents Windows FFmpeg from manufacturing frames to fill gaps. High-rate GPU publishing starts at up to 2 Mbps while WebRTC measures available bandwidth. The current encoder keeps sending while a higher-rate replacement prepares its first keyframe. The desktop checks for new remote frames every 1/120 s while video is visible.

Chat underlines HTTP and HTTPS links using the existing text layout. Click to open a validated address in the system browser. Drag to select. Other schemes, embedded credentials and control characters are rejected. No automatic navigation, preview fetch, backend changes or database migration. Retain the signed 0.2.49 packages and manifest for rollback.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --test chat-hover --bin screenshare --no-fail-fast -- web_links:: links_open desktop_selection browse:: gpu_encoder:: capture_start_tests video_policy:: media_stats::","environment":"Windows MSVC, headless Slint","result":"PASS","source":"self-reported","artifact":"windows-050.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --test chat-hover --bin screenshare --no-fail-fast -- web_links:: links_open desktop_selection browse:: gpu_encoder:: capture_start_tests video_policy:: media_stats::","environment":"Arch container, headless Slint","result":"PASS","source":"self-reported","artifact":"linux-050.json"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"python screenshare/scripts/desktop-media-fixtures.py share-120 --fast-capture --target-dir E:/Temp/flint-253-updater/wtarget --evidence-dir E:/Temp/flint-120-050/checks --name gpu300","environment":"Windows, FFmpeg H.264 AMF, local LiveKit, synthetic 1280x720 input at 300 fps with a 120 fps target","result":"PASS","source":"self-reported","artifact":"gpu300.json"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"python screenshare/scripts/desktop-media-fixtures.py share-120 --target-dir E:/Temp/flint-253-updater/wtarget --evidence-dir E:/Temp/flint-120-050/checks --name gpu120b","environment":"Windows, AMF and local LiveKit with synthetic 1280x720 input at 120 fps","result":"PASS","source":"self-reported","artifact":"gpu120b.json"}
  ],
  "limitations": ["Receipts under E:/Temp/flint-120-050/checks. The original sender peaked at 127.1 fps with 120 fps input and 320.2 fps with the forced fast source. Pacing alone still had a one-second stall. The first normal-speed retest collided with the closing fixture port before startup and was retried.", "15-second samples. Decoder statistics come from WebRTC. The unoptimized RGBA consumer is slower. Physical desktop capture, visible refresh, external navigation and internet calls were not exercised. Hosted CI pending at submission."]
}
```
