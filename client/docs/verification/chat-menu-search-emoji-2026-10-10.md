# Chat menu, inline search and emoji — local review

Base: current remote `integration`, commit `8a072c097bae008de3ef88f00cd808fa52e9cae8`.
The originally attached `work` checkout was older and was not used for these fixes.
No server, shared contract or hosted workflow changed. GitHub CI was not used.

The compact message menu captures the clicked message ID/text, follows its row
geometry on resize, and dismisses when that row leaves the viewport. Four rows
replace unsupported placeholders: Copy text, View source, Edit and Delete.
Existing permission checks and delete confirmation remain. Copy uses Slint's
clipboard operation on the original Unicode text and closes without an actor
request or another dialog. View source is a compact anchored selectable panel.

Message search is an inline conversation panel using the existing debounce,
cancellation, pagination and reveal controller. The composer and Send remain
interactive during search. Opening search focuses its input without the composer
stealing initial focus; changing the account/conversation dismisses it.
Existing tests cover replacement/cancellation, scope and epoch fences, preview
metadata, unloaded history reveal and draft preservation.

Reaction SVG artwork no longer inherits the single-color UI icon tint. Text uses
a pinned OFL Noto Color Emoji derivative with the explicit family OrbitChat Color
Emoji. Its ASCII cmap entries are excluded, so ordinary text still uses Inter.
Emoji glyphs/GSUB, copyright/license, upstream/derived SHA-256 and a reproducible
development transformation are retained. Package license inventory includes it.

Regression tests drive real offscreen pointer/keyboard events, an owned in-memory
clipboard, resized message geometry, search plus Send and reaction color pixels.
The GPU probe renders the actual conversation to an offscreen Vulkan texture;
its emoji scene checks yellow glyphs and a red heart. The final screenshot was
visually inspected and includes Polish/CJK text and a skin-tone variant.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e ORBITCHAT_MESSAGE_ACTIONS_ARTIFACT_DIR=/source/client/artifacts/chat-review/ui-final -e ORBITCHAT_UI019_ARTIFACT_DIR=/source/client/artifacts/chat-review/ui-final orbitchat-chat-review cargo test --locked --no-default-features --features desktop --workspace",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0; headless and synthetic fixtures; media feature disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/rust-tests-final.json; rust-tests-final.log — 218 passed, 4 ignored, 0 failed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-chat-review cargo clippy --locked --no-default-features --features gpu --workspace --all-targets -- -D warnings",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0; headless and synthetic fixtures; media feature disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/clippy.json; clippy.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-chat-review cargo fmt --all -- --check",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0; headless and synthetic fixtures; media feature disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/rust-fmt-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:tooling",
      "environment": "Linux workspace, Node 24.19.0 / npm 11.9.0; local static/workflow-source checks only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/tooling-final.json — 19 passed, 5 PowerShell-dependent checks skipped"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-chat-review cargo build --locked --no-default-features --features gpu",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0; headless and synthetic fixtures; media feature disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/gpu-build-complete.json; gpu-build-complete.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-chat-review target/debug/orbitchat --gpu-probe /source/client/artifacts/chat-review/emoji-gpu-complete.png cpu emoji",
      "environment": "Headless Slint FemtoVG/WGPU30; Vulkan; Mesa 25.0.7 llvmpipe CPU adapter, not physical GPU",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/emoji-gpu-complete.json; emoji-gpu-complete.png — 225 yellow emoji pixels, 121 red heart pixels"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec orbitchat-chat-review target/debug/orbitchat --verify-fonts",
      "environment": "Same owned Docker guest; actual offscreen Slint software renderer, bundled outline fonts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/font-glyphs.json — actual Latin/digit/emoji/CJK glyph checks"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features desktop",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0; headless and synthetic fixtures; media feature disabled",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/chat-review/initial/rust-tests-failed.log",
      "reason": "Initial implementation: three UI checks failed (menu keyboard/geometry expectations and search focus). Corrected; final workspace run exited 0. An earlier attempt at the same command rejected unspaced Slint subtraction syntax; its output was retained in the session only."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node --test client/native/tests/theme-contract.test.mjs client/native/tests/workflow-contract.test.mjs client/scripts/windows-services.test.mjs client/native/scripts/windows-signing-contract.test.mjs",
      "environment": "Linux workspace, Node 24.19.0",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "none — initial terminal output; see execution notes",
      "reason": "js-yaml was not installed. npm ci with an owned /tmp cache corrected the environment; final tooling command passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN — native Windows tests and package smoke",
      "environment": "No Windows executor attached",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "This session provides a Linux executor only."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "NOT RUN — full media/service, real Secret Service and native package matrix",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0; headless and synthetic fixtures; media feature disabled",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run; ignored tests listed in rust-tests-final.log",
      "reason": "No full service/media stack, isolated keyring or Arch/pacman package fixture provisioned. Four Cargo ignores require those separate fixtures."
    }
  ],
  "limitations": [
    "All verification is local. GitHub CI was intentionally not run or used, as requested.",
    "Based on integration 8a072c097bae008de3ef88f00cd808fa52e9cae8; modifications are local and uncommitted. Source fingerprints: client/artifacts/chat-review/source-index.json.",
    "Color bitmap text requires the default FemtoVG/WGPU renderer. Slint's optional software renderer retains monochrome outline text; picker/reaction SVGs keep their colors in both renderers.",
    "Windows, native Arch packages, physical GPU/media devices, screen readers, production services, signing and publication were not validated. Media-specific Rust modules were excluded.",
    "Five local tooling tests requiring PowerShell were skipped; four Rust tests require an isolated keyring or updater/pacman guest."
  ]
}
```

## Execution notes

Every PASS above corresponds to process exit 0. The local evidence wrapper is
`node .github/scripts/test-evidence.mjs run RESULT.json -- EXECUTABLE ARGS...`;
it records `source: local-process`, exit status and timestamps and does not
invoke GitHub Actions. No CI links exist for this task.

Docker `rust:latest` resolved to digest
`sha256:6ff07edce8775d0f64be7aba9197229407301bddf2054d62c27b541a6238a181`.
The owned guest mounts the repository and a read-only public CA bundle, with
no host display, audio, camera or other media-device mounts. It uses dbus,
fontconfig, xkbcommon/Wayland build headers and CPU Mesa Vulkan. Tests run with
`DISABLE_TELEMETRY=1`. Debian/Linux verification does not establish native Arch
package or Windows acceptance.

Earlier implementation failures remain under `client/artifacts/chat-review/initial/`.
The initial GPU screenshot showed a white heart despite colored faces.
Visual inspection identified Inter's symbol glyph taking precedence; explicit
emoji family selection corrected it. The final oracle checks the red heart
separately, so colored faces alone cannot pass.

Tooling dependencies were prepared with
`DISABLE_TELEMETRY=1 npm ci --cache /tmp/orbitchat-npm-cache --ignore-scripts --no-audit --no-fund`.
An earlier install without an owned cache failed on inaccessible default npm
cache storage. Dependencies install only as development tooling, not app runtime.

Font transformation was reproduced with
`python client/native/scripts/prepare-color-emoji.py /tmp/orbitchat-original-color-emoji.ttf /tmp/orbitchat-reproduced-color-emoji.ttf`.
Byte comparison passed, with derived SHA-256
`5e72895db9ed7de10e7fe38d82cd48c447c17fbb56dda4b6d9bc331e2dcfdfa8`.
ASCII exclusion and emoji inclusion were checked with fontTools 4.61.1.
`python -m py_compile client/native/scripts/package.py client/native/scripts/prepare-color-emoji.py`
and `git diff --check` also exited 0.

The broader native workspace tests cover HTTP/session/realtime, drafts, message
permissions/edit/delete/reactions, uploads and updater/package authority paths.
This is a targeted code review and local regression check, not a claim that every
repository defect or platform issue has been ruled out.
