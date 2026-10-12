# Clicks lost during attachment refresh — Flint 0.2.8

Root cause: ChatController recreated the complete Slint message model for every
transfer-progress event. A mouse press belonged to the old message delegate;
after the refresh, its release never completed a click. Thumbnail updates also
replaced models. The approved focused headless scenario reproduced this:
ordinary image/video clicks and decode worked, but a press followed by a progress
event and release did not open the preview.

The client now keeps message delegates when the conversation and ordered message
IDs are unchanged, updates changed rows in place, and reuses nested attachment
and reaction models. Thumbnail and draft updates preserve delegates as well.
Conversation/order changes still replace the model to avoid retargeting a
pending click to another message. Returning to a conversation resets background
preview attempts so older uncached attachments can be loaded again.

## Backend inspection

Read-only production metadata and object-stat inspection found 15 ready
attachments, all 15 objects present with matching sizes, no missing ready-file
checksums/sizes, and no extensionless ready filenames. GET metadata and content
use the same UploadService authorization. An observed API traceback was in the
WebSocket receiver, not the upload path. No backend/schema/object-data changes
are required for the reproduced client defect. This is not authenticated HTTP
download acceptance for every user/file.

## Test Evidence

The user explicitly allowed one brief headless click/decode scenario after
initially requesting no tests. The same scenario was refined and rerun during
diagnosis; no full suite was executed. Synthetic PNG/WebM/WAV files only,
MinimalSoftwareWindow only, no visible host GUI/camera/microphone/audio output.

Exact command (Windows):
cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --bin screenshare cached_image_video_and_audio_decode_from_owned_fixtures -- --nocapture --test-threads=1

- Isolated pointer/decode diagnostic: PASS.
- Cached/uncached preview-controller diagnostic: PASS.
- Press → progress refresh → release before fix: FAIL, exit 101, preview stayed closed.
- Same targeted scenario after fix: PASS, exit 0; 1 passed, 62 filtered out; runtime 2.71 seconds.
- Linux runtime, full suites, physical device/audio and hosted CI: NOT RUN; only the bounded probe was authorized.

Machine process receipts and retained logs are in media-preview-repair-evidence/.
The behavioral probe used the fixed source before the version-only 0.2.8 bump.
Native packages are built from the recorded release tree.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --bin screenshare cached_image_video_and_audio_decode_from_owned_fixtures -- --nocapture --test-threads=1","environment":"Windows 11 x64; MinimalSoftwareWindow; owned synthetic PNG/WebM/WAV; no real media devices","result":"PASS","source":"self-reported","artifact":"media-preview-repair-evidence/attachment-probe-after.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"NOT RUN — full native tests and runtime UI/media acceptance","environment":"Owned Arch Linux build container","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"User authorized only the bounded headless diagnostic; no broader test expansion."}
  ],
  "limitations":["No physical Windows/Linux GUI, actual speaker playback or authenticated download acceptance on user accounts was run.","Backend objects were inspected read-only; permission policy and backend code were not changed.","Hosted CI was not run."]
}
```

## Publication

Native 0.2.8 from code commit 6c4367e669572c73e8748d299e8f0ae9568220bb is active on 192.168.1.16. Windows and Linux release builds, signing and publication exited 0. Eight published paths match their inventory; prior 0.2.7 and Android metadata are retained. Exact commands and outcomes are in [TEST-EVIDENCE.json](media-preview-repair-evidence/TEST-EVIDENCE.json). Tracked log renderings normalize trailing whitespace; original streams remain in the task evidence directory and hashes are recorded. An initial readback expected a mistyped Android fingerprint; corrected from the prior publication receipt without changing published files, and the failed attempt is retained.
