# Flint UI/session fixes — 2026-10-11

Based on origin/integration b93ea5e, isolated branch fix/flint-ui-session-polish.
The supplied G:/pobrane/flint-gui.zip defines the retained client layout/assets.
No broad refactor or new Rust dependency. Desktop release 0.2.4; Android unchanged.

Fixed: Remember me border/focus/text clicks; per-message plus/empty space;
reaction addition remains in Message options. Chat follows initial load, own send,
incoming messages only at the bottom, and later content/viewport height changes;
history readers retain position and prepend anchors. Latest-message shortcut added.
Profile pictures, solid/gradient samples and the profile capsule use real alpha
masks because the pinned software renderer does not implement rounded clipping
or rounded gradient fills. Settings sound cards no longer overlap camera options;
all existing controls remain, including the final button at 720x560. Settings
wheel delta changes from x4 to x1 over blank space, buttons and sliders; chat
wheel speed and nested picker scrolling retain their existing behavior.

The login preference no longer discards the nonsecret system-vault marker after
a temporary restore failure. The adapter exposes safe provider failure reasons.
Existing secure OS vault, cookie rotation, backend validation, expiry/revocation,
remember-off storage policy and logout tombstones remain in force.

The real UI ran and rendered on Windows and Linux in headless mode. PNGs were
visually inspected. No visible desktop acceptance is claimed. Windows has two
focused tests plus the preview; Linux has the same two tests, preview, one API
restoration test and four short phases of one existing real-keyring restart test.
No complete suite was run.

Packages and operator instructions: screenshare/artifacts/release-0.2.4/
and screenshare/docs/UI_SESSION_UPDATE.md. Production is not changed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/ui-polish-task/linux-check.py\"]",
      "environment": "Arch Linux Docker; no host display/devices/network; Windows supervisor manifest records actual docker/process exit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-build-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/ui-polish-task/linux-check.py\"]",
      "environment": "Arch Linux Docker; no host display/devices/network; Windows supervisor manifest records actual docker/process exit",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-build.json",
      "reason": "Initial circle-swatch implementation needed borrowing Color for the pinned Slint mix API. Final build v2 passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/ui-polish-task/linux-keyring-only.py\"]",
      "environment": "Arch Linux Docker; no host display/devices/network; Windows supervisor manifest records actual docker/process exit",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-keyring-v2.json",
      "reason": "Separate unlock helper did not initialize the new login collection. Start the owned foreground daemon with --unlock and an stdin-only disposable password; v3 passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/ui-polish-task/linux-keyring-only.py\"]",
      "environment": "Arch Linux Docker; no host display/devices/network; Windows supervisor manifest records actual docker/process exit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-keyring-v3.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/ui-polish-task/package-linux.py\"]",
      "environment": "Arch Linux Docker; no host display/devices/network; Windows supervisor manifest records actual docker/process exit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/ui-polish-task/linux-verify.py\"]",
      "environment": "Arch Linux Docker; no host display/devices/network; Windows supervisor manifest records actual docker/process exit",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-verify.json",
      "reason": "Chat/Settings tests, actual UI preview and API restoration test exited 0, then the new provider fixture failed because the default collection had not been initialized. Corrected standalone keyring fixture passed v3."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--release\",\"--bin\",\"screenshare\",\"--example\",\"profile-preview\",\"--test\",\"chat-history-scroll\",\"--test\",\"settings_scroll\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-build-v2.json",
      "reason": "Initial circle-swatch implementation needed borrowing Color for the pinned Slint mix API."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--workspace\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--release\",\"--bin\",\"screenshare\",\"--bin\",\"orbitchat-update\",\"--bin\",\"orbitchat-release\",\"--example\",\"ui-polish-preview\",\"--test\",\"chat-history-scroll\",\"--test\",\"settings_scroll\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-build-v3.json",
      "reason": "UI callback was added while an earlier build was still compiling; that intermediate build used the earlier generated interface. Final frozen-source build v4 passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--workspace\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--release\",\"--bin\",\"screenshare\",\"--bin\",\"orbitchat-update\",\"--bin\",\"orbitchat-release\",\"--example\",\"ui-polish-preview\",\"--test\",\"chat-history-scroll\",\"--test\",\"settings_scroll\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-build-v4.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--release\",\"--bin\",\"screenshare\",\"--example\",\"profile-preview\",\"--test\",\"chat-history-scroll\",\"--test\",\"settings_scroll\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-build.json",
      "reason": "Initial locked build: two owned workspace package versions in Cargo.lock still needed updating."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:/orbi chat/screenshare/target/release/deps/chat_history_scroll-257f1ff2eb5be6d2.exe\",\"--nocapture\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-chat.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/ui-polish-task/prepare-windows.ps1\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:/orbi chat/screenshare/target/release/deps/settings_scroll-711889abf5f6fc24.exe\",\"--nocapture\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-settings.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "[\"I:/orbi chat/screenshare/target/release/examples/ui-polish-preview.exe\"]",
      "environment": "Windows MSVC/static CRT; software Slint, owned synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-visual.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --release --manifest-path screenshare/Cargo.toml --test chat-history-scroll; cargo test --offline --locked --release --manifest-path screenshare/Cargo.toml --test settings_scroll; /build/release/examples/ui-polish-preview; cargo test --offline --locked --release --manifest-path screenshare/Cargo.toml -p screenshare --lib restoration_tests",
      "environment": "Actual Arch container; each of the four subprocesses exited 0 before the separate initial keyring failure",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-verify.json and linux-snapshots/"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Inspect actual headless-rendered PNGs: login keyboard focus, solid/gradient profile, Settings top/bottom at 720x560, incoming/outgoing chat",
      "environment": "MinimalSoftwareWindow actual Slint renderer, synthetic account and rectangular image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/windows-snapshots/"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Inspect actual headless-rendered profile-gradient.png and minimum-window Settings snapshots",
      "environment": "Actual Arch container Slint software rendering",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-ui-session-evidence/linux-snapshots/"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Visible desktop login/restart with a real account and graphical installed upgrade",
      "environment": "Physical desktop and production account",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Repo prohibits visible host GUI; tested real Linux Secret Service in isolated D-Bus/home and refreshed authentication against an owned mock API instead."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Full workspace/all-target test suite",
      "environment": "Local/hosted complete regression suite",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Owner requested only bounded compilation and focused verification."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "Visible desktop login/restart with a real account and graphical installed upgrade",
      "environment": "Physical desktop and production account",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Repo prohibits visible host GUI; tested real Linux Secret Service in isolated D-Bus/home and refreshed authentication against an owned mock API instead."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Full workspace/all-target test suite",
      "environment": "Local/hosted complete regression suite",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Owner requested only bounded compilation and focused verification."
    }
  ],
  "limitations": [
    "No visible host GUI, real production account restart, physical Linux installation or hardware/media tests.",
    "Linux persistence proved with an actual Secret Service provider restart; authentication refresh/revocation/expiry used an owned mock API, not the production backend.",
    "No backend/contract/infra/migration/Android changes or production deployment.",
    "Local child-process receipts are not hosted CI. GitHub required checks will be respected.",
    "Retained intermediate compilation and isolated-provider fixture failures; final Windows/Linux builds and the corrected keyring fixture passed."
  ]
}
```
