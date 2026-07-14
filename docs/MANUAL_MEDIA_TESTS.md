# Manual media validation checklist

No real-device item was performed on 2026-07-13 because repository policy forbids host media and
visible GUI access. Automated Electron tests used fake media and synthetic RGB/color patterns only.
Run this checklist later on dedicated disposable Windows and Ubuntu machines with explicit consent.
The broader install, upgrade, uninstall, accessibility, reliability, and evidence requirements are
in `MANUAL_RELEASE_CHECKLIST.md`.

- [ ] Microphone permission allow/deny, input, selection, disconnect, mute/unmute, reconnect.
- [ ] Camera permission allow/deny, received frames, off/on, selection, disconnect, reconnect.
- [ ] Alice/Bob join a real LiveKit room; Charlie is denied; grants are minimal.
- [ ] Synthetic voice record/preview/cancel/upload/receive/play and maximum-duration rejection.
- [ ] Synthetic screen source publishes; remote dimensions and RGB regions are correct/nonblank;
      stop/reconnect removes and restores tracks correctly.
- [ ] Windows system audio is reported active only after a real audio track is published.
- [ ] Linux clearly reports video-only fallback and never claims system audio.
- [ ] Keyboard focus, accessible names/states, recording/media controls, error announcements, and
      screen-reader output are manually verified.

Record OS build, package SHA-256, hardware/driver, portal/PipeWire versions, exact result, and
redacted logs. Never relabel synthetic evidence as real-device evidence. Current color-source and
receiver paths are covered by prior synthetic tests, but no new real RGB/system-audio evidence was
produced in this final run.
