# Windows playback route and Android stream warmup

The user's actual call provided a concrete source-to-output diagnosis: Windows decoded nonzero phone microphone and stream PCM with receive gates enabled. The active Flint CoreAudio session was on Line 2 (Virtual Audio Cable), the communications default; normal media output was PRO X 2 LIGHTSPEED. Both gains were 1.0 and sessions were unmuted. Prior process-wide loopback tests also included virtual endpoints, so they could pass without proving sound at the intended output.

Select the existing normal system playback endpoint before room connection on Windows. Do not change Windows global defaults. Other platforms retain existing routing. Log route selection without device/user identifiers. The regression probe now captures only the default multimedia endpoint; virtual cable output does not count as physical/default output evidence.

Android screen capture starts at min(target FPS,15) for 2 seconds, then restores the selected target FPS and capture options (including orientation changes), with generation cancellation. Original dimensions/bitrate preferences are retained. This reduces startup workload; zero latency or universal target FPS is not claimed. A physical Gallery capture test checks restoration of 60 FPS target alongside actual nonzero captured audio and background-preview gates.

## Test Evidence

Candidate compilation and physical readback pending at the runtime-source commit. Final executed outcomes are recorded in RELEASE_0.2.21.md after publication. Windows/Android target checks only; Linux compilation/package validation remains required. No GitHub CI; no raw speech, PCM, private profiles or room tokens will be committed.
