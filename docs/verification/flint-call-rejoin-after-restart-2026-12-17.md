## Summary

A call accepted before the app restarts is restored from the server as `accepted`, but the new process holds no local media intent. Pressing **Call** in that conversation used to send a new `start` invitation; the server rejects it with `409 call_busy` while the restored call is still active, so the call immediately ended. The client now rejoins the restored accepted call and requests media for it instead.

## Test Evidence

Local Windows MSVC run on `fix/flint-call-rejoin-after-restart` based on `origin/main` a41fed16. The regression test fails on the pre-fix control (rejoin branch disabled) and passes with the change.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare restored_accepted_call_rejoins_instead_of_starting_busy_invitation","environment":"Windows MSVC, workspace .cargo config (+crt-static), loopback HTTP fixture","result":"PASS","source":"self-reported","artifact":"none"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare restored_accepted_call_rejoins_instead_of_starting_busy_invitation","environment":"Pre-fix control: same code with the rejoin branch disabled","result":"FAIL","source":"self-reported","reason":"Elapsed timeout after 8 s waiting for the media-token request: without the fix the client sends a new start invitation instead of rejoining, reproducing the 409 call_busy loop.","artifact":"none"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare restored_accepted_call_rejoins_instead_of_starting_busy_invitation","environment":"Linux x86_64","result":"NOT RUN","source":"self-reported","reason":"Windows host only in this session.","artifact":"none"}
  ],
  "limitations": ["Loopback HTTP fixture and headless signaling path only; no physical microphone or LiveKit call was placed.", "The blank application window reported after a GPU driver update is a separate rendering issue and is not addressed by this change."]
}
```

## Contract/coordination updates

None: no API, realtime, permission or storage contract changed.

## Acceptance criteria and remaining limitations

With a restored accepted call, pressing Call requests a media token for the existing call id and sends no new `start`/`accept` invitation. When the token request is denied, the call state is cleared with `CallFailed`. The Linux run was not performed. The GPU-related blank window remains open.
