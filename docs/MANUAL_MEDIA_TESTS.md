# Manual media validation checklist

No item in this checklist was performed on a real device during the 2026-07-13 review. Execute it
only on dedicated Windows/Linux test machines with test accounts and non-sensitive media sources.
Never run it in the user's active session.

## Preconditions

- Use a release build produced from the accepted `integration` commit.
- Use a disposable server/database and dedicated LiveKit room with minimal grants.
- Use test camera/microphone hardware and a synthetic desktop test pattern; never capture private
  screens or conversations.
- Confirm recording consent, OS permission state, log redaction, and artifact retention policy.
- Record OS/build, hardware, drivers, display protocol, PipeWire/portal version where relevant,
  package checksum, and exact test accounts.

## Voice and microphone

- [ ] Permission denial is clear and does not claim an active track.
- [ ] Alice and Bob obtain scoped tokens; Charlie is denied.
- [ ] Join, publish, receive, mute, unmute, deafen UI, leave, and reconnect work.
- [ ] Device removal/default-device change is handled without a stale indicator or leaked track.
- [ ] Room grants contain only the required room/join/publish/subscribe permissions.
- [ ] Synthetic voice recording can start, stop, preview, cancel, upload, receive, and play.
- [ ] Duration and MIME metadata are correct; invalid audio and maximum duration are rejected.

## Camera

- [ ] Fake-camera track publishes and is received remotely before testing a physical test camera.
- [ ] Camera off removes or mutes the track as documented; camera on restores it.
- [ ] Permission denial, device failure, and device disappearance are announced accessibly.
- [ ] Tracks, elements, and listeners are disposed after leave/reconnect.

## Screen sharing and color

- [ ] User gesture and trusted source selection are required.
- [ ] Synthetic red/green/blue test regions are visible remotely, nonblank, and correctly ordered.
- [ ] Dimensions and frame orientation are correct; no grayscale conversion or channel swap occurs.
- [ ] Stop removes the remote track; reconnect restores or clears state exactly as designed.
- [ ] Permission/portal denial presents a clear error and no false sharing state.
- [ ] Windows system-audio state becomes active only after an audio track is published.
- [ ] Linux/unsupported paths state video-only fallback and never claim audio is shared.

## Evidence

Preserve screenshots of the synthetic source and received frame, logs with credentials redacted,
Playwright traces only for failure/retry, LiveKit participant/track metadata, and package hashes.
Record each result as pass/fail/not performed. A synthetic result must never be relabeled as a
real-device result.

Current synthetic evidence is listed in `docs/RELEASE_REPORT.md`. The reviewed source and received
color-bar frames were distinguishable and nonblank; system audio and all real-device checks remain
not performed.

