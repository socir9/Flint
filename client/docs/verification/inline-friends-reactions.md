# Inline friends and recent message reactions

Integration base: `4b2e7c99166b79e645c3136ed76fa032d844a4f7`. Final source hashes are in `inline-friends-reactions/tested-source.json`.

Add friend and Requests occupy the main workspace and leave navigation available. Requests display incoming/outgoing state, with Accept and Decline directly on pending incoming rows. Sending a friend request keeps search open, removes the sent result and displays confirmation. Opening search restores keyboard focus. Delayed request refreshes cannot reopen a dismissed page or replace Add friend.

Message reactions open a compact horizontal strip based on the supplied screenshot: five recent/suggested color emoji, Previous/Next and a smiley-plus that opens the full named list inside the conversation. The compact layout shows three choices with a narrow open sidebar. Successful additions move the emoji to the front of persisted per-account preferences; removals/failures do not record it. The full list uses all 12 reactions accepted by the server. The existing composer emoji catalog is separate. No backend/API contract, release version or production deployment changes.

Local tests exercise actual pointer/native input at 1280×800, 800×600 and 640×480: navigation, incoming-only actions, outgoing labels, paging, keyboard Next, full-list opening, Unicode dispatch, color pixels and Escape. Preference tests cover old files, deduplication, round trips and switching accounts. Local HTTP fixtures cover Accept/Decline endpoint selection, malformed/stale/outgoing rejection without writes, retry after failure and keeping search open after sending. Canonical reaction tests verify history notifications only on successful additions. Existing workspace regressions run in the same suite.

Final Linux desktop-feature workspace: 233 passed, 4 ignored. Strict Clippy, formatting and four theme checks passed. Source build image uses rust:slim digest `sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581` plus disposable-container native build libraries; source and CA bundle are mounted separately. No host display/audio/device access.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-inline-tests cargo test --locked --no-default-features --features desktop --workspace -- --test-threads=1",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/inline-tests-attempt1.log",
      "reason": "Initial implementation: library 77 passed/2 ignored; UI 47 passed/1 failed. Reopening friend search left keyboard focus on navigation at 800px. Fixed input focus revision; final run passes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-inline-tests cargo test --locked --no-default-features --features desktop --workspace --no-run",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/reaction-strip-build-process.json",
      "reason": "Initial compact-strip layout derived its visible count from a viewport width that depended on the count. Slint rejected the binding loop. Replaced it with an explicit responsive count; final build passes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-inline-tests cargo test --locked --no-default-features --features desktop --workspace -- --test-threads=1",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/reaction-strip-tests-attempt1-process.json",
      "reason": "First compact-strip test iteration: UI 49 passed/1 failed. The existing color assertion still sampled the old popup coordinates. Corrected it to check actual strip and full-list pixel regions; final run passes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-inline-tests cargo test --locked --no-default-features --features desktop --workspace -- --test-threads=1",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/inline-tests-process.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec orbitchat-inline-tests cargo test --locked --no-default-features --features desktop --workspace -- --test-threads=1",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/inline-tests-process.json; friend_page_tests use owned loopback HTTP fixtures"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-inline-tests cargo clippy --locked --no-default-features --features desktop --workspace --all-targets -- -D warnings",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/inline-clippy-process.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-inline-tests cargo fmt --all -- --check",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/inline-format-process.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "node --test client/native/tests/theme-contract.test.mjs",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/inline-theme-process.json"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Inspect offscreen PNGs of add-friend, requests, compact reactions and all reactions at 1280x800 and 640x480 using view_image; verify readable labels, direct actions, colored emoji, paging arrows, smiley-plus and available navigation.",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/ (eight synthetic screenshots)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-inline-tests cargo test --locked --no-default-features --features desktop --workspace -- --test-threads=1",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "client/docs/verification/inline-friends-reactions/workspace-results.txt",
      "reason": "Four existing opt-in tests are ignored: two keyring tests require an isolated unlocked Secret Service fixture, and two updater tests require isolated installed-package fixtures. These fixtures are not provisioned."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --workspace",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 media/GPU matrix not run",
      "reason": "The owned container checks the desktop feature and common controller/API code; full media/GPU SDK and packaging matrices are not provisioned."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --workspace",
      "environment": "No Windows runner available in this Linux cloud environment.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 Windows tests not run",
      "reason": "Only a Linux executor is available. Windows/MSVC compilation, packaging and native desktop runtime were not tested."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/verify-ci-backend.py",
      "environment": "Owned Debian 13.7 x86_64 Docker container, Rust/Cargo 1.99.0, DISABLE_TELEMETRY=1, offscreen Slint software renderer; desktop feature enabled, media/GPU features disabled.",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 full backend fixture not run",
      "reason": "Backend contracts are unchanged; controller regressions use owned loopback Axum fixtures, not a deployed backend or LiveKit stack."
    }
  ],
  "limitations": [
    "Windows, Arch package acceptance, release builds, physical devices, real desktop portals and full media/GPU matrices are not certified by these Linux offscreen tests.",
    "The full reaction list contains all 12 Unicode reactions accepted by the existing server contract; unsupported composer emoji, including the clap shown in the example, are not offered as reactions. The initial strip uses waving hand instead.",
    "Recent reactions are account-local preferences and are recorded only after a successful reaction-add API response; removals and failures do not change their order.",
    "Local process manifests derive their result from process exits. PR text remains self-reported; hosted CI was NOT RUN locally and no hosted result is claimed."
  ]
}
```
