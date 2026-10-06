# Client ownership

Own `client/**`, client CI and client coordination documentation. Rust/Slint is
the canonical application. Preserve backend/shared contract/service fixture
boundaries and extend the existing native verification/packaging paths.

Tests are local and headless. Use owned synthetic sources/private containers;
never launch visible host GUIs or access host camera, microphone, audio, screen,
notifications, X11, Wayland or PipeWire. Set `DISABLE_TELEMETRY=1`. Preserve
historical artifacts, unrelated processes/worktrees and credentials. Never
force-push, rewrite shared history or merge to main.

Run applicable tests and include structured Test Evidence with exact commands,
platform, process exits, artifacts and limitations. Do not treat self-reported
PASS, an upload or a routing contract as platform/hardware/portal acceptance.
No production or hosted validation is authorized for PR #121.
