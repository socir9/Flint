# Stage E — Rust regression stabilization

Status: IN PROGRESS. No promotion of #224 is authorized by these partial results.

The independent stabilization branch is based on C+D `b6f9173071344f98f5fb322e3668e5e1f877f8fe`. PR #223 stays OPEN/DRAFT and unchanged. ACK #225 remains a separate dependency.

Confirmed findings:

- ACK: startup fixture races the connected refresh; retain #225 ordered WS marker and all unread/ACK assertions. C+D baseline 4/10 and E 1/10; E+#225 full workspace 364 PASS, 0 FAIL, 17 ignored, exit 0 before these additional fixes.
- Video: real FFmpeg7 on C+D generated 90 frames and spawned the player in 14ms, but the original test received zero frames in its 509ms observation window while the clock advanced from 0.100 to 0.496. All owned processes were reaped. Other failures reproduce with FFmpeg5. The test now waits for a complete frame, then requires frame and clock progress after every gain change. Count >3, clock >0.25s, PID, generation and audio-liveness assertions are retained; decoder liveness and RGBA/generation checks are stronger. Production playback code is unchanged.
- Sidebar: the first load checkpoint times out with has_picture=false and incoming_size=125, before rendering. It also fails in isolation. A 20x40 raster is unnecessarily enlarged to1024x2048; the same path for30x60 took5899ms with four CPU workers. Small artwork now retains native pixels; larger artwork keeps the2048 bound and existing filter. The UI deadline remains2s. The real composer also receives keyboard input.

Focused fixed targets: **53 PASS, 0 FAIL, 0 ignored, exit0**. Source SHA-256 values are in [fix-source.json](evidence/stage-e-rust-stabilization/fix-source.json). Final branch matrix, source commits, Clippy, formatting and GitHub status will replace this provisional report after execution.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--test\", \"emoji-rendering\", \"--test\", \"gui_zip_ui\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux x86_64 Docker; Rust1.98.0, Clang21, Slint1.18.1, FFmpeg7.1.5; SDL dummy; owned headless fixtures.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-rust-stabilization/fix-focused-targets.json",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 native Windows Rust regression",
      "environment": "No native Windows runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Linux executor only."
    }
  ],
  "limitations": [
    "Final combined E+#225+stabilization gate and repetition matrix are IN PROGRESS.",
    "17 default ignored tests in the baseline workspace are not counted as PASS.",
    "Android preview/JVM not run: changed production module is desktop-only; Android lifecycle code is unchanged.",
    "This is local process evidence, not hosted CI authority."
  ]
}
```
