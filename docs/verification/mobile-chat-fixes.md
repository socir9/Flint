## Summary

Show private message previews and keep the public lock screen version redacted. Keep the optional background connection off by default. Android users who want it can enable **Keep chat connected** in Flint settings and allow the **Background messaging** channel. Android can still stop the app.

Support WebP in generic downloads and long presses on media. Use one confirmed Delete action for both DM participants. The server must include 6dc46a49. A read-only check of the public API specification found no description of this permission on the live DELETE endpoint. No live deletion or deployment was attempted.

## Test Evidence

Base 45b007c4. Local receipts in /tmp/flint-fixes-1220 with telemetry disabled. Tests used synthetic inputs and a disposable emulator.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover --no-fail-fast","environment":"Slint software renderer and local HTTP fixture, 136 client and 16 chat tests including 403 then 204, dismissal and confirmation","result":"PASS","source":"self-reported","artifact":"chat.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"bash /tmp/flint-fixes-1220/arm.sh","environment":"Rust and Slint Android arm64 release library check with NDK 27.2","result":"PASS","source":"self-reported","artifact":"android-arm.json"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"bash /tmp/flint-fixes-1220/server.sh","environment":"Python 3.12, 10 contract and defensive tests plus 5 local MessageService tests with mock storage, recipients and event sink","result":"PASS","source":"self-reported","artifact":"server.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"bash /tmp/flint-fixes-1220/compose.sh -PflintLocalStack=true -PflintLocalApi=http://127.0.0.1:19081/api/v1/","environment":"Offline JDK 17 and Gradle 8.11.1, 46 unit tests and debug APKs for local emulation","result":"PASS","source":"self-reported","artifact":"compose-final.json"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"bash /tmp/flint-fixes-1220/instrument.sh","environment":"Headless Android 15 API 35 x86_64, 7 tests with loopback MockWebServer and generated media. Covers notification text and privacy, service toggle, persisted and live alerts, WebP, long presses and refused then accepted deletion","result":"PASS","source":"self-reported","artifact":"device-final.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example media-preview","environment":"Headless desktop media example, FFmpeg test sources and dummy audio","result":"FAIL","source":"self-reported","artifact":"media.json","reason":"The old click hit the image instead of the video. Updated the control positions for the current layout."},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example media-preview","environment":"Headless desktop media example, FFmpeg test sources and dummy audio","result":"FAIL","source":"self-reported","artifact":"media-render.json","reason":"The check ran before thumbnails loaded. Added a bounded wait for both."},
    {"platform":"Linux","kind":"automated","area":"visual","command":"/home/blender/Downloads/screenshare/integration-work/flint-package-target/debug/examples/media-preview","environment":"Headless desktop media example, FFmpeg test sources and dummy audio","result":"FAIL","source":"self-reported","artifact":"media-layout.json","reason":"The old click hit the image instead of the video. Updated the control positions for the current layout."},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example media-preview","environment":"Headless desktop media example, FFmpeg test sources and dummy audio","result":"PASS","source":"self-reported","artifact":"media-controls.json"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-hover","environment":"Windows MSVC","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Linux workspace. Hosted Windows status is separate."}
  ],
  "limitations": ["No physical China ROM device or Windows host. Backend permission fixtures used mocked persistence. No release packages were published."]
}
```
