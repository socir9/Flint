# Attachment previews for Windows and Linux — Flint 0.2.7

The composer shows a clickable image/video thumbnail or audio/file card before
sending, and keeps it visible while uploading. Clicking media in the composer
opens the in-app viewer. Sent media uses a private temporary copy only after its
size and SHA-256 match the completed upload; otherwise it uses the existing
authenticated download. This also provides immediate previews for large outgoing
media without downloading the same file again.

Message cards support the first and additional attachments. An explicit click on
uncached media opens/plays it when the verified download completes; background
preloads never play media or open Save dialogs. Images open the viewer, audio/video
retain pause, seek and volume controls, and ordinary files open Save. Thumbnail
models survive progress updates and are cleared when their source paths leave
the active chat/draft. A draft player stops when the attachment is removed, sent,
the chat changes or the account resets.

No backend or contract change. Shared Android model/callback declarations are
kept compatible with the common Rust adapter; the Android updater remains 0.2.6.
Native 0.2.7 keeps the transition Arch payload required by older installed helpers.

## Test Evidence

Tests were explicitly skipped at the user's request. Build/signing/publication
results are separate process receipts in `attachment-preview-evidence/`.
The first Windows release build exited 101 because a new Upload type reference
lacked its module qualification; that failure is retained, and the corrected
Windows release build exited 0. An initial development build was deliberately
interrupted in favor of the cached release build.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"NOT RUN — cargo test --locked --manifest-path screenshare/Cargo.toml; headless UI/media acceptance","environment":"Windows 11 x64","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"User explicitly requested no tests."},
    {"platform":"Linux","kind":"automated","area":"client","command":"NOT RUN — cargo test --locked --manifest-path screenshare/Cargo.toml; headless UI/media acceptance","environment":"Owned Arch x86_64 Docker on 192.168.1.16; no host GUI/media mounts","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"User explicitly requested no tests."}
  ],
  "limitations": [
    "Compilation and signing do not establish runtime playback or visual acceptance.",
    "Interactive selection, clicking, upload/download, decoding, seek/volume and physical sound/device behavior were not exercised.",
    "Decoding depends on FFmpeg support for the selected file; images, recognized audio/video and file cards are handled.",
    "No hosted CI or Android APK/device run was performed."
  ]
}
```

## Publication and build receipts

Native update metadata on 192.168.1.16 identifies 0.2.7 from code commit e32156d4b4f705ffbbb4a87c8411ca7d93ce61fd. Eight server paths match their release inventory. Prior 0.2.6 artifacts are retained; Android remains 0.2.6. Windows release build exited 0 in 148.375 seconds; Linux release build exited 0 in 581.006 seconds. Windows packaging/signing, both Arch packages, native manifest signing and publication exited 0. Exact commands, failed intermediate attempts and machine receipts are in [TEST-EVIDENCE.json](attachment-preview-evidence/TEST-EVIDENCE.json). Tests remain NOT RUN.
