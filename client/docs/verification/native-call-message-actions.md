# Native calls, message actions and arbitrary attachments

Worktree: `fix/native-call-message-actions`, based on `integration` at `f582274`.
Date: 2026-10-08. Final executed local gates passed. Windows: 265 passed / 8 ignored; Linux: 250 passed / 8 ignored; backend: 318 passed.

## Implemented behavior

- Pointer clicks no longer leave the keyboard focus ring on ordinary or media
  buttons. Keyboard activation and visible keyboard focus remain available.
- The message actions opener is on the right for both the first and subsequent
  messages in an author group. The supplied Slint/SVG design is integrated into
  the real application, with all five rows visible at 640x480 without scrolling.
  Existing permissions, Unpin, moderator deletion, Escape and outside dismissal
  continue through the Rust controller.
- Unknown file extensions use `application/octet-stream` and retain their original
  bytes. The backend accepts this only for ordinary attachments; integrity,
  authorization, quarantine/scanning and download headers remain enforced.
  Avatar, voice and recognized inline media checks remain strict. See
  [backend evidence](../../../server/docs/verification/opaque-attachments.md) and
  [CR-018](../../../docs/coordination/client-contract-requests.md).
- The owned Arch/WSL GPU probe mounts only GPU drivers/device, project and caches.
  It never mounts host display/audio sockets. Mesa Dozen requires an explicit
  experimental-adapter opt-in in the offscreen probe; the normal desktop renderer
  keeps its default selection policy. The result reports driver and opt-in state.

## Live RTC diagnosis and repair

The installed Windows 0.1.9 log recorded `call_connect` at
`2026-10-08T18:50:14.511Z`, then `ice_timeout` after 15,079 ms. Matching LiveKit
1.13.3 logs showed failed ICE checks with no received responses. Both public
TCP ports (9447 signaling and 7883 ICE/TCP) accepted connections, and a bounded
UDP probe reached the Docker-published port.

The SFU had three network interfaces. Packet headers showed incoming ICE on
`192.168.96.2:7882`, while the SFU sent its checks from the isolated backend
address `192.168.80.3:7882`. The latter also appeared unchanged on the external
interface. This is a deployed network-selection failure, not a missing UI action.

After checking zero active participants, only the live LiveKit configuration was
changed: `rtc.ips.includes: [192.168.96.0/20]`, the inspected egress network that
receives the published port. The exact prior configuration is retained with
restricted permissions at
`/opt/orbitchat-backups/rtc-interface-20261008T194530Z/before.yaml`.
Only `orbitchat-production-livekit-1` was restarted; its restart exited 0.

- Before SHA-256: `b09ed0e01a0dfecd126bd5365faf1438be83e74693b3a5ae34a23ed2f643cc4b`.
- After SHA-256: `00103ea92249678192e3a72a4b38a980d075b7228b9a02eadeaaa65cd4c208b9`.
- Container-mounted readback matched the after hash; health was `healthy` and the
  RTC UDP listener was only `192.168.96.2:7882`.
- The same public Rust probe went from two approximately 15-second failures to
  successful single/dual-peer connections in 169/1,068 ms, both process exit 0.
  Tokens were short-lived, restricted to fresh diagnostic rooms and passed only
  through process input. No real user profile or capture/output device was used.

The RTC filter must follow the published media egress subnet if deployment
networks are recreated. Do not replace this live configuration with the generic
example without preserving the inspected network policy. No router or firewall
setting was changed. New client binaries and opaque-upload API behavior are not
published/deployed by this report.

## Final verification and retained attempts

Full native workspace tests and strict all-target/all-feature Clippy passed on
Windows and Arch. Windows real HTTP/WebSocket/headless Slint acceptance includes
creating a community/channel, pin/reveal/unpin and administrative flows. The
corrected pointer/keyboard screenshots and message menu are retained below.

Public synthetic audio also passed in both peer modes: Linux received 5,000 and
5,269 nonzero decoded samples; Windows received 4,905 and 4,826. An initial audio
probe used hidden diagnostic publishers and did not receive audio; the corrected
test grant setup and original failure are retained separately.

The first Linux full run failed the then-old pixel classifier, an upload queue
case and the pre-existing Wayland fixture. The upload case passed in isolation
and in the final sequential full suite. The Wayland failure was independently
reproduced (18 pass / 1 failure): separate callback.done and delete_id writes
raced final display close. The fixture now sends both events in one batch, keeps
all protocol/error assertions, and passed the full suite plus 25 consecutive
direct runs. Initial Windows pixel assertions counted exact colors incorrectly,
then four blue slider pixels as mint; the final hue check excludes blue and both
pointer/keyboard states pass. No product assertion or coverage threshold was
removed to obtain a passing result.

Docker's default subnet pools were exhausted on the first fixture start. A new
owned fixture used an explicit 10.253.77.0/24 subnet; no old network or volume was
pruned. The initial GPU probe hid the non-conformance-certified Dozen adapter;
the explicit test-only opt-in then rendered 1,024,000 pixels on the RX 9060 XT
with 926 distinct colors and checked theme color encoding.

Independent read-only review found no blocking source defects. Its Wayland
follow-up approved the event-batching fix. No visible host GUI or physical
media device was used. Source commits are prepared after local verification;
the retained process manifests honestly have no hosted-CI identity.

## Review artifacts

- [All five menu actions at 640x480](native-call-message-actions/message-actions-640x480.png)
- [Menu at 125% text size](native-call-message-actions/message-actions-640x480-text125.png)
- [Right-side message openers](native-call-message-actions/message-openers.png)
- [Pointer state](native-call-message-actions/media-button-pointer.png) and [keyboard state](native-call-message-actions/media-button-keyboard.png)
- [Actual Linux GPU render](native-call-message-actions/linux-amd-slint.png)

## Reuse the owned GPU environment

The retained container is `orbitchat-call-actions-linux`. Reproduce from the
existing Arch image with `python client/native/scripts/probe-linux-wsl-gpu.py
--keep --vendor amd`; optional `ORBITCHAT_NATIVE_TARGET_VOLUME` and
`ORBITCHAT_NATIVE_CARGO_VOLUME` select existing owned build caches. The probe
builds current source, reports its actual adapter and preserves process logs.
Do not mount host X11/Wayland/PipeWire sockets into it.

## Test Evidence

The linked manifests derive outcome from child-process exit status. This JSON
report itself is self-reported, as required by CONTRIBUTING.md. Additional exact
backend static commands and original failures are in the backend report.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"fmt\",\"--all\",\"--\",\"--check\"]",
      "environment": "Cargo workspace source formatting",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/fmt.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--workspace\",\"--release\",\"--locked\"]",
      "environment": "Rust/MSVC, GStreamer SDK, offscreen Slint",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/windows-workspace-tests.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--workspace\",\"--release\",\"--locked\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch Docker container, headless, sequential test execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/linux-workspace-tests.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"clippy\",\"--workspace\",\"--all-targets\",\"--all-features\",\"--locked\",\"--\",\"-D\",\"warnings\"]",
      "environment": "Rust/MSVC, all targets and features",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/windows-clippy.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"clippy\",\"--workspace\",\"--all-targets\",\"--all-features\",\"--locked\",\"--\",\"-D\",\"warnings\"]",
      "environment": "Owned Arch Docker, all targets and features",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/linux-clippy.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"I:\\\\OrbitChat-BuildCache\\\\windows-native\\\\release\\\\orbitchat.exe\",\"--verify-live-ui\",\"I:\\\\orbi chat\\\\.worktrees\\\\call-message-actions\\\\client\\\\native\\\\artifacts\\\\call-message-actions-backend-v2\\\\owner.json\"]",
      "environment": "Native client with newly owned PostgreSQL/Redis/storage/LiveKit/API fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/windows-live-ui.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"/build/release/orbitchat\",\"--gpu-probe\",\"/workspace/client/native/artifacts/call-message-actions/linux-amd-slint.png\",\"amd\"]",
      "environment": "Arch/WSL2, real RX 9060 XT, Mesa Dozen experimental opt-in, offscreen",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/linux-amd-gpu-process.json",
      "reason": "Exit 0; wrapper-produced local-process manifest, not CI evidence"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "/build/release/examples/rtc-connect-probe",
      "environment": "Scoped synthetic room/tokens on stdin; deployed TLS endpoint; native synthesized PCM, no physical media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/live-rtc-audio-after.json",
      "reason": "Both single/dual-peer modes exited 0 and received nonzero decoded PCM"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "I:\\OrbitChat-BuildCache\\windows-native\\release\\examples\\rtc-connect-probe.exe",
      "environment": "Scoped synthetic room/tokens on stdin; deployed TLS endpoint; native synthesized PCM, no physical media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/live-rtc-audio-windows.json",
      "reason": "Both single/dual-peer modes exited 0 and received nonzero decoded PCM"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/deps/orbitchat-6cdb80f441e885f5\", \"--exact\", \"ptt_ui::wayland_drop::tests::native_guest_queue_delivers_drop_and_cancels_changed_destination\", \"--nocapture\", \"--test-threads=1\"]",
      "environment": "Owned Arch container; rebuilt native test with private Wayland Unix-socket fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/wayland-repeat.json",
      "reason": "25 consecutive executions, all exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/backend-coverage.json --cov-fail-under=90 --junitxml=/artifacts/backend-full-v2-junit.xml",
      "environment": "Owned PostgreSQL/Redis/storage/LiveKit fixture; competing fixture API paused then restored",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-call-message-actions/backend-summary.json",
      "reason": "318 passed; 97.9741% coverage; exact static gates and retained failures in backend report"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --release --locked",
      "environment": "Initial parallel native run; old media-pixel classifier and unbatched Wayland fixture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "native-call-message-actions/linux-workspace-tests-attempt1.json",
      "reason": "Three failures: stale pixel classifier, upload queue case (passed isolated/sequential), Wayland fixture teardown race. Corrected final full run exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --release --locked (ignored cases)",
      "environment": "Default native workspace test selection",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "native-call-message-actions/windows-ignored-tests.json",
      "reason": "Eight explicit ignored cases require a private MP4, owned media lifecycle grants, certificate-store changes, or Linux keyring/privileged-package fixtures. Public PCM probes do not replace them."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --release --locked (ignored cases)",
      "environment": "Default native workspace test selection",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "native-call-message-actions/linux-ignored-tests.json",
      "reason": "Eight explicit ignored cases require a private MP4, owned media lifecycle grants, certificate-store changes, or Linux keyring/privileged-package fixtures. Public PCM probes do not replace them."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "NOT RUN \u2014 native Windows Python backend",
      "environment": "Windows host",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Backend tests execute in Docker/Linux per project policy; native Windows client was tested separately"
    }
  ],
  "limitations": [
    "Hosted CI has not been used or inspected as validation; local results are not CI-produced.",
    "No physical microphone, camera, speakers, host screen, or native compositor acceptance was performed.",
    "Linux hardware rendering used experimental Mesa Dozen over WSL/D3D12; native AMD/Intel Linux drivers are not qualified.",
    "Public RTC hostname was tested from this local network, not from a second independent external network.",
    "Only the live RTC configuration repair is deployed. New client binaries and the opaque-upload API change require delivery.",
    "Unsigned/default-development local builds are not new public releases or installer/update acceptance."
  ]
}
```
