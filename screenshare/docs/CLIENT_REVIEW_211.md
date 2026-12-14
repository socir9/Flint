# Client review — integration and PR #211

Reviewed the native Rust/Slint client at integration fffe06df and PR #211 at b6cb9ea8. Inspected UI scrolling, packaging, attachment decoding/playback, authenticated transport, session persistence, and account-bound continuations. This is a focused source review, not a claim of exhaustive security coverage.

## Findings addressed

- **P1 — Image decoding could exceed the configured buffer budget.** `DynamicImage::from_decoder` does not reserve the output allocation against `Limits::max_alloc`; RGBA conversion can expand grayscale pixels further. The decoder now reserves the larger of its native output and RGBA8 output before reading pixels. FFmpeg frame fallback uses the same decoder policy and caps encoded stdout instead of collecting it without a bound. Tests cover an oversized BMP header, grayscale/16-bit buffer sizes, and retained full-resolution local media behavior. The 256 MiB budget limits these buffers, not the process's aggregate RSS or FFmpeg's internal allocations.
- **P2 — Scroll speed decreased sharply across the 60 px threshold (PR review).** A 60 px delta moved 600 px while 61 px moved only 61 px. One shared monotonic policy accelerates small deltas up to 120 px, preserving full notches and larger native deltas. Regression checks both directions at 0, 1, 10, 12, 59, 60, 61, 120 and 121 px.
- **P2 — Settings volume sliders used a different wheel policy (PR review).** `MediaSlider` now calls the same shared policy as `Action` and `ThemedScroll`. The test waits for layout animation, clicks each actual audio slider to prove the hit target, then verifies scrolling without a volume change. Old fixture offsets were updated for the current sidebar settings layout.
- **P2 — The updater bridge advertised an unavailable Flint icon (PR review).** Preserve the standard `applications-internet` icon only in the bridge; the regular package retains Flint's icon. This avoids adding hicolor paths rejected by older signed helpers. The package fixture checks both launcher executables, both icon choices, and unchanged source inputs.
- **Additional hardening — Explicit attachment protocol policy.** All six production attachment tool paths now request only `file,pipe`. The installed FFmpeg already rejects HTTP references from local DASH playlists with its default `file,crypto,data` policy, and refuses HLS content under a nonstandard MP4 extension. No working SSRF was demonstrated on this version. The regression uses a DASH playlist named MP4 and requires rejection under our exact `file,pipe` policy; this makes the application policy explicit without claiming a newly fixed exploitable vulnerability.

PR #211's menu-pointer and regular launcher changes are retained. No backend contracts, signing trust, production deployment, or release artifacts changed.

## Test Evidence

Final checks: 85 passed across UI (4), library (73), media (4) and packaging (4); 5 existing library tests ignored. Commands below retain the three failed attempts and their reasons. Source changes were tested in the worktree before this report was added. Native checks used the existing headless runner and persistent cache; no host devices or desktop sockets were mounted.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 0,
      "passed": 73,
      "ignored": 5
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 101,
      "reason": "Initial HLS fixture under an MP4 extension was rejected by FFmpeg format detection before exercising the requested protocol policy; replaced with a recognized DASH fixture. 72 passed, 1 failed, 5 ignored on this attempt."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare -- media::tests::",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 0,
      "passed": 4
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test settings_scroll --test chat-history-scroll --test ui_layout",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 0,
      "passed": 4
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --manifest-path screenshare/Cargo.toml -p screenshare --test settings_scroll --test chat-history-scroll --test ui_layout",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 101,
      "reason": "New test callback returned PhysicalRegion instead of unit (E0308); corrected before the passing UI run."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test settings_scroll --test chat-history-scroll --test ui_layout",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 101,
      "reason": "Initial offline attempt could not resolve md-5 from the existing cache; online dependency fetch subsequently succeeded."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python3 -m unittest discover -s screenshare/scripts -p 'test_*arch*.py'",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 0,
      "passed": 4
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "git diff --check",
      "environment": "Linux x86_64; local managed environment; native Rust checks in orbitchat-cloud-native:integration; Rust 1.98.0; DISABLE_TELEMETRY=1; headless/dummy audio only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/CLIENT_REVIEW_211.md",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare --test settings_scroll --test chat-history-scroll --test ui_layout",
      "environment": "Windows runner unavailable in this Linux workspace",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "No Windows runner/toolchain execution environment is attached."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open message menus at each alignment and inspect native Qt scrolling and launcher behavior on a desktop",
      "environment": "Managed headless container; no desktop session",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "No native desktop acceptance session; this task uses headless checks. Qt is unavailable in the prepared test image."
    }
  ],
  "limitations": [
    "Five pre-existing library tests remain ignored by the default suite (GPU/SFU, explicit microphone fixtures, real FastAPI/MinIO transfer).",
    "Windows, Android runtime acceptance and native desktop visual checks were not run.",
    "CI evidence for the final commit must be read from GitHub Actions; this local report is self-reported.",
    "The image budget limits individual encoded/decoded buffers, not aggregate process RSS or FFmpeg internal memory."
  ]
}
```
