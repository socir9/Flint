# Native media controls repair and update delivery

Base: integration716e202. User authorized changes, PR creation and merge, plus
complete files for a server-side application update. No production deployment.
Tests run at final validation only; UI may be rendered headlessly while editing.

- Filter actual endpoint roles; exclude Windows/Pulse speaker-monitor loopbacks
  from microphone choices without filtering by localized friendly names.
- Fix microphone-monitor output negotiation, retaining upstream PCM meter,
  cancellation, selected-device identity and saved gains. Show dBFS meter levels.
- Preserve selected settings per account/restart; device selection commits before
  a microphone test can start; asynchronous refresh uses current saved IDs.
- Expose VP8/H264/VP9/AV1/H265 with native encoder/decoder availability. Never claim
  codec support from an SDK enum or silently publish a different codec.
- Screen-sharing video cap: Auto or 250..50000kbps. Manual cap uses one stream.
  Audio dropdown controls actual call microphone Opus bitrate16..192kbps, including
  while sharing; no new system-audio-capture claim. User confirmed screen sharing,
  not recording to file.
- Version 0.1.2 for monotonic updates from 0.1.1. Build/sign Windows ZIP + Setup,
  Arch package and Ed25519 metadata through existing private authority. Prepare a
  local feed/handoff bundle and operator instructions; do not publish to live feed.
- Final local Windows/Arch quality + package + owned API/RTC/codec checks;
  independent review; PR/merge to integration; preserve worktrees/profiles/history.

Physical capture/GUI and hosted CI are outside validation under project policy.
