# Native media controls0.1.2 — local evidence

Base:716e202. Windows and Linux source/behavior checks completed locally before
commit. Kept process records distinguish base identifiers from final code. See
[process records](media-controls-results.json) and [settings behavior](../NATIVE_SETTINGS.md).

## Changes and actual causes

- WASAPI2 reports speaker loopback as Audio/Source. Explicit provider metadata and
  configured-element loopback filtering keeps those endpoints out of microphones,
  without guessing from friendly device names. Pulse monitors are also excluded.
- Local microphone test forced mono S16/48k on the playback endpoint. Independent
  conversion/resampling now supports endpoint-native stereo/F32/44.1k; tests assert
  actual PCM, pre-output-gain RMS, zero gain and cancellation. UI uses dBFS levels.
- Device selection cannot be overtaken by the mic watch. Accepted selection survives
  call/preview generation changes; current saved IDs drive refreshed models and
  restart indices. Preferences remain account-isolated and coalesced/flushed.
- AV1/H265 choices use actual native capabilities. VP8/H264/VP9/AV1 negotiated codec,
  encoded statistics and changing decoded frames passed on both systems; H265 is
  unavailable on both and stays honestly labelled. Decoder conversion now uses
  libyuv ABGR to produce RGBA bytes; old RGBA selected the alpha byte as color.
- Screen video limit is Auto or 250–50000kbps; manual limit uses one stream to cap
  aggregate bandwidth. Call microphone Opus offers 16/32/64/96/128/192kbps and applies
  on the next call. User confirmed screen sharing, not recording to a file.
- Version 0.1.2 allows a real monotonic update from 0.1.1. Windows package verification
  follows its exact current producer receipt rather than a hardcoded0.1.1 filename.
- Linux activation is dry-run by default, with explicit CAS/lock, pinned verifier FD,
  trusted ownership/ancestors, signed freshness immediately before metadata swaps,
  immutable package hashing/staging and optional signed rollback time renewal.

## Environment and retained initial failures

Windows used shared target `I:/orbi chat/.worktrees/slint-rust-client/client/native/target`
and SDK `I:/orbi chat/.worktrees/slint-rust-client/.tmp/native-deps/gstreamer`, jobs12,
CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0,
DISABLE_TELEMETRY=1. Arch used `orbitchat-slint-arch`, repo:/workspace,
`orbitchat-rust-ci-target-pr121-20261004`:/build,
`orbitchat-rust-ci-cargo-pr121-20261004`:/cargo and a private node_modules volume,
jobs6, clang/clang++, same incremental/debug controls. Private runtime validation
uses the reviewed public policy and `ORBITCHAT_PRIVATE_RUNTIME_VERIFY=1`.
No signing credentials entered builds/tests.

Initial failed logs are retained under artifacts/media-controls: obsolete unused
Model import and new Clippy array-chunk style; old logout fixture expected an empty
guest device despite newly persisted fixture selection; codec test mistook constant
alpha for color (shared decoder fixed); a missing extension-trait import and overly
tight RGB/YUV quantization tolerance. Current checks passed after correction.
Activation RED tests covered verifier substitution, root UID bypass and expiry during
copy; final 36 passed. Static build's first host/proc-macro flag failure and initial
noexec temporary test-mount failure remain recorded. No previous artifact deleted.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments @(\"python\",\"scripts/verify.py\",\"--output\",\"artifacts/media-controls/windows-matrix.json\")",
      "environment": "Local Windows11; Rust1.98; GStreamer1.28.7; development trust",
      "artifact": "media-controls-results.json: windows_quality",
      "result": "PASS",
      "source": "self-reported",
      "reason": "29 commands exited 0; includes headless Slint, media negotiation/regressions, Rust tests/clippy, release GUI subsystem2."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/package.py windows; python scripts/verify-windows-package.py",
      "environment": "Complete0.1.2 ZIP extracted without SDK on PATH",
      "artifact": "media-controls-results.json: portable_windows",
      "result": "PASS",
      "source": "self-reported"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "scripts/verify-windows-api.ps1 (ORBITCHAT_NATIVE_PROFILE=release, ORBITCHAT_NATIVE_VERIFY=all)",
      "environment": "Fresh owned Windows backend/MinIO/LiveKit; synthetic accounts/sources; headless UI",
      "artifact": "artifacts/media-controls/windows-integration-final.log; media-controls-results.json: owned_media.Windows",
      "result": "PASS",
      "source": "self-reported",
      "reason": "Parent exited 0. All 3 owned lifecycle/codec cases ran. Negotiated MIME, encoded frames/bytes and changing decoded frames verified for VP8/H264/VP9/AV1."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run [local controlled mounts] orbitchat-slint-arch bash scripts/verify-arch.sh",
      "environment": "Local Arch Docker; Rust1.99; private public policy; no host devices/display",
      "artifact": "media-controls-results.json: linux_quality and arch_processes",
      "result": "PASS",
      "source": "self-reported",
      "reason": "24 quality commands plus actual pacman lifecycle, private updater guard, installed dependencies and software WGPU exited 0."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python scripts/verify-ci-backend.py --profile debug",
      "environment": "Fresh owned Compose fixture; Arch acceptance container; synthetic PCM/video",
      "artifact": "artifacts/media-controls/linux-integration.log; media-controls-results.json: owned_media.Linux",
      "result": "PASS",
      "source": "self-reported",
      "reason": "Parent exited 0; HTTP/WS/private uploads/headless UI and all 3 lifecycle/codec cases. VP8/H264/VP9/AV1 actual roundtrips passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python -B -m unittest -v test_activate_native_feed",
      "environment": "Owned offline container, temporary filesystem, stub verifier",
      "artifact": "artifacts/media-controls/feed-verifier/activation-review-unit-process.json",
      "result": "PASS",
      "source": "self-reported",
      "reason": "36 tests exited 0 after RED verifier replacement/ownership/expiry regressions. No crypto claim from stub tests."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python -B /evidence/run-activation-e2e.py; static orbitchat-release verify-manifest --config PUBLIC_POLICY --manifest SIGNED_MANIFEST",
      "environment": "Owned offline Linux/scratch; actual signed historical0.1.0/0.1.1 packages; no new signing",
      "artifact": "media-controls-results.json: verifier, activation_review, activation_e2e",
      "result": "PASS",
      "source": "self-reported",
      "reason": "Genuine signatures, tamper rejection, expired retained renewal, exact activation/backups and stale CAS exercised. Static verifier no loader/shared-library dependency."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "orbitchat.exe --snapshot OUTPUT 1280 900 settings-screen 1; settings-voice; settings-connection; inspect PNGs",
      "environment": "Actual software Slint; synthetic fixture labels",
      "artifact": "client/docs/images/media-controls; artifacts/media-controls/previews",
      "result": "PASS",
      "source": "self-reported"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Read-only source review of media selection/cancellation and activation verifier/freshness guards",
      "environment": "Independent review; final fixes checked",
      "artifact": "Task source review",
      "result": "PASS",
      "source": "self-reported",
      "reason": "Reported lifecycle and two activation blockers fixed with regressions; no remaining concrete blockers."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Physical microphone/speaker/camera acceptance",
      "environment": "Host hardware",
      "artifact": "none",
      "result": "NOT RUN",
      "source": "self-reported",
      "reason": "Project forbids host capture; synthetic constrained endpoint proves negotiation and meter behavior, not user device acceptance."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Physical devices/Wayland/GPU acceptance",
      "environment": "Physical Linux desktop",
      "artifact": "none",
      "result": "NOT RUN",
      "source": "self-reported",
      "reason": "Headless/CPU rendering and synthetic media only."
    }
  ],
  "limitations": [
    "HOSTED_CI NOT USED FOR VALIDATION; no workflow dispatch/retry.",
    "H265 is exposed as encoder unavailable on these bundled runtimes; no fabricated successful H265 publication.",
    "Audio bitrate controls actual call microphone Opus, including during sharing; no new desktop-audio capture.",
    "0.1.2 signed update artifacts and final local handoff acceptance follow clean integration merge; no production activation is authorized."
  ]
}
```
