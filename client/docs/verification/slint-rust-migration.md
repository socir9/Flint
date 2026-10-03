# Rust/Slint migration checkpoint — 2026-10-03/04

The supplied Slint UI now compiles in Rust, with neutral dark/light/navy themes,
atomic persisted appearance preferences and an actual offscreen verification
backend. Windows and Arch release binaries have been compiled. This is the first
migration milestone, **not a completed OrbitChat MVP**: auth, realtime, chat,
attachments, media, notification/tray and updater logic still need to move from
the preserved TypeScript reference. No mock is used as a normal network fallback.

Original sources and their unrelated changes are untouched at `I:/orbi chat`.
The migration worktree is `I:/orbi chat/.worktrees/slint-rust-client`, branch
`feat/slint-rust-client`, based on freshly fetched integration
`44fe2c59f73612db8c61586368c6c3a7111ff267`. The source-only checkpoint contains 49
files. Source-preservation commits: `072a0e2`, `40fff57`.

## Implementation and task boundaries

- P0-01/P0-02: source preservation, compile the supplied UI, real offscreen screenshots.
- P1-01/P1-02: neutral shared theme tokens, semantic control states, contrast checks,
  explicit dark/light/navy preferences, apply before showing the window and drain
  background saves on shutdown. No plaintext credentials are written.
- Early P2: modal X/Escape/outside-click, explicit composer focus/draft preservation,
  accurate Rust/Slint About and actual AboutSlint attribution. The clock preference
  and formatter are tested; application-wide timestamp integration awaits Rust chat.
  IME, PTT, profile API/avatars and all overlay permutations remain unverified.
- P10: native cross-vendor WGPU and explicit software rendering; Windows portable
  package and Arch pacman package; native jobs added to existing client CI.
- P11-01: current #17/#98–#117 requirements/comments and PR #118 archived;
  [tracker #120](https://github.com/socir9/OrbitChat/issues/120); 164 concrete legacy
  candidates recorded, with no deletion before native parity. #116, backend/shared
  dependency updates and PR #118 remain open.

Rust owns these migrated preferences and rendering paths. The provided
TypeScript source remains a reference, and its original local shared changes are
preserved in the original checkout/checkpoint. Its native runtime is not newly
certified by these Rust tests. No backend/contract/production file is changed.

## Executed checks and inspected pixels

The Windows matrix uses Windows x86_64, Rust/Cargo 1.98.0, Node 22.16.0 and
Python 3.10.11. Arch uses an isolated Docker Desktop Linux container, Arch rolling,
Rust/Cargo 1.99.0 and Node 26.10.0. All ten commands in each completed matrix
returned exit 0: fmt, check, five Rust preference tests, three Clippy configurations
(GPU/all features, headless, desktop/software), three theme contract tests, release
build, real Slint keyboard/setting callbacks and build-info.

`--verify-ui` exercises the actual Slint composer: first character, modal focus
isolation, Escape, retained draft/focus, one Enter send callback, busy guard,
theme changes, writer shutdown and preference restore. Synthetic fixtures and
temporary preference files are used; no real accounts, devices or host desktop.

The AMD probe renders the actual Slint scene through FemtoVG/WGPU30 on **AMD
Radeon RX 9060 XT / Vulkan / DiscreteGpu**, then reads 1,024,000 pixels and checks
them against the scene's theme color. Intel's requested adapter is unavailable;
that probe exited 1. This proves no Intel hardware execution. Arch's installed
package renders through **llvmpipe / Vulkan / Cpu**, explicitly reported as
software. Linux physical AMD/Intel, Windows Direct3D and visible-window/Wayland
portal tests are NOT RUN.

Every image below was opened with `view_image` and its actual pixels inspected.
The source BEFORE is 1280×800. AFTER covers 800×600, 1280×800, 1920×1080 and
135% text. Native OS DPI changes and complete accessibility acceptance remain NOT RUN.

| Image                                                                  | Inspection                                                             |
| ---------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| [BEFORE 1280×800](slint-rust/before-1280x800.png)                      | Confirmed blue-tinted surfaces and low-contrast auxiliary text         |
| [AFTER 800×600](slint-rust/final-800x600-chat.png)                     | Neutral panels, readable wrapped content, controls/composer contained  |
| [AFTER 1280×800](slint-rust/final-1280x800-chat.png)                   | Neutral main/side/member surfaces and distinguishable controls         |
| [AFTER 1920×1080](slint-rust/final-1920x1080-chat.png)                 | Stable rail/sidebar/member layout across wide window                   |
| [Settings 800×600 / 135%](slint-rust/final-800x600-settings-large.png) | All theme/text/clock/About actions and X remain reachable              |
| [Light settings](slint-rust/final-1280x800-settings-light.png)         | Standard-widget palette and application tokens switch together         |
| [Light login](slint-rust/final-800x600-login-light.png)                | Preserved layout with readable form fields and preferences entry       |
| [About 800×600](slint-rust/final-800x600-about.png)                    | Rust/Slint text, spacing, legal attribution and real AboutSlint widget |
| [Windows AMD](slint-rust/windows-amd-gpu.png)                          | Correct dark pixel encoding in actual hardware-rendered UI             |
| [Installed Arch WGPU](slint-rust/arch-wgpu-software.png)               | Correct dark pixels in actual installed binary on CPU Vulkan           |

## Packaging and original failures

The Arch package `orbitchat-rust-0.1.0-1-x86_64.pkg.tar.zst` was built with
makepkg, source SHA-256 checks, installed through pacman, tested offscreen,
checked with ldd and then removed. The installed executable, desktop entry and
dependency inventory were checked. makepkg's dependency check is bypassed only
for packaging the already compiled binary; pacman installation checks the actual
declared dependencies and ldd checks missing runtime libraries.

Windows's final zip statically links the VC runtime and contains the native executable, project license and 606 dependency
license/notice inventory entries from the resolved Cargo graph. No Node/Electron
runtime is included. Extraction/start were tested on the current Windows host;
a clean Windows VM and installer install/uninstall remain NOT RUN.

Observed failures are retained, not promoted to PASS:

1. Initial backendless compilation: generated embedded SVG resources required a
   decoder absent from the backendless runtime. Headless builds now embed software
   textures; desktop/GPU builds embed normal resources. Both variants pass Clippy.
2. Theme tests initially failed 3/3 (navy canvas, muted contrast, missing semantic
   states). After tokens/control changes, all 3 pass.
3. Preference tests initially failed 4/5 (no persistence, midnight/noon formatting,
   no file creation, corrupt/oversized acceptance). All 5 now pass.
4. Slint initially rejected a global init callback and cross-conditional element
   IDs. Window initialization and local focus-revision bindings now compile and
   execute through the real keyboard harness.
5. The first GPU readback image was gamma-encoded twice. Adding a real scene-color
   assertion reproduced failure (exit 1); an unorm target now matches dark pixels.
6. Clippy found constant chunks and a nested condition; both were corrected, with
   all-feature/headless/software matrices rerun using `-D warnings`.
7. ZIP generation failed on normalized license timestamps before 1980. ZIP bounds
   are now clamped and the final archive is written atomically; integrity passes.
8. Initial Arch packaging generated an empty debug subpackage alongside the main
   archive, failing the one-package check. `!debug` matches Cargo's stripped
   debug-info profile; the corrected package/install/render/uninstall passes.
   [Original failed process manifest](slint-rust/arch-package-failed-debug.json).
9. Windows PE inspection found an unbundled `VCRUNTIME140.dll` dependency. The new
   portable verifier reproduced it (exit 1). The static-CRT build and the final extracted-package verifier now both pass (exit 0), without an unbundled VC runtime dependency.
10. Built-in GitHub MCP returned 404 for the private repo. An official pinned MCP
    server with transient Git credential-helper authentication works. A bulk PR
    query stalled and was cancelled; bounded MCP search returned all eight current
    open PRs. No credentials or raw transport logs are exported.

## Tools and GitHub

- GitHub: actual official MCP issue/PR reads, requirement archive, open-PR search,
  tracker creation and draft PR operations. The helper uses the pinned official
  image; credentials remain transient process data and are never configuration.
- Serena: real symbol overview for provided TypeScript; separate Rust project
  activated with installed rust-analyzer, Rust preference symbols inspected and
  the headless snapshot function changed through `replace_symbol_body`.
- CodeAct: Hyperlight ran a source inventory via sandboxed `call_tool` over 13
  supplied source/UI files. This was actual execution, not ordinary grep labeled
  as semantic analysis.
- Graphify: existing graph was confirmed stale; the current Rust-only graph was
  rebuilt (79 nodes / 141 edges). It is not a claimed Slint semantic index.
- Cargo, Docker, makepkg/pacman, process-derived evidence wrappers and view_image
  supplied execution and visual evidence. No subagents or Codex/Security reviews.

## Test Evidence

All report entries are self-reported. Linked local-process manifests derive PASS/
FAIL from child exit codes. They are local evidence with no hosted CI identity;
initial manifests have null source-commit context because the code was an
uncommitted worktree during execution. Hosted CI provenance is recorded separately.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-final.json -- python scripts/verify.py --output artifacts/windows-verification.json",
      "environment": "client/native; Windows x86_64, Rust 1.98.0, Node 22.16.0, Python 3.10.11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/windows-final.json and slint-rust/windows-verification.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-verify.json -- python scripts/verify.py --output artifacts/arch-verification.json",
      "environment": "client/native in owned Arch Linux Docker container, Rust 1.99.0, Node 26.10.0, no host media/display devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/arch-verify.json and slint-rust/arch-verification.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-amd-probe.json -- target/release/orbitchat.exe --gpu-probe artifacts/windows-amd-gpu.png amd",
      "environment": "Windows; AMD Radeon RX 9060 XT, actual offscreen FemtoVG/WGPU30 Vulkan render",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/windows-amd-probe.json and slint-rust/windows-amd-gpu.png"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-intel-probe.json -- target/release/orbitchat.exe --gpu-probe artifacts/windows-intel-gpu.png intel",
      "environment": "Windows; no Intel adapter available",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "slint-rust/windows-intel-probe.json",
      "reason": "Exit 1: requested adapter unavailable; Intel hardware acceptance NOT RUN"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-gpu-software.json -- /usr/bin/orbitchat-rust --gpu-probe artifacts/arch-wgpu-software.png cpu",
      "environment": "Installed Arch pacman binary; Vulkan llvmpipe Cpu, explicitly software",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/arch-installed-gpu-software.json and slint-rust/arch-wgpu-software.png"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "bash scripts/verify-arch.sh (docker start -a orbitchat-slint-arch-final-20261003)",
      "environment": "Owned Arch Docker container; makepkg SHA checks, pacman install, installed --verify-ui, ldd, desktop/license presence, pacman uninstall",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/arch-package.json and slint-rust/arch-installed-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-package.json -- python scripts/package.py arch (first attempt)",
      "environment": "Arch default makepkg debug-package option",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "slint-rust/arch-package-failed-debug.json",
      "reason": "Exit 1: main plus empty debug package violated one-package check; corrected !debug attempt passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-package.json -- python scripts/package.py windows",
      "environment": "Windows portable release zip with embedded UI resources and dependency licenses",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-portable.json -- python scripts/verify-windows-package.py",
      "environment": "Windows portable static-CRT zip; PE imports and extracted synthetic Slint UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/windows-portable.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-portable-before-static.json -- python scripts/verify-windows-package.py",
      "environment": "Windows original dynamic-CRT archive",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "slint-rust/windows-portable-before-static.json",
      "reason": "Exit 1: unbundled VCRUNTIME140.dll; corrected static-CRT package passed"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open BEFORE 1280x800 and actual AFTER chat 800x600/1280x800/1920x1080, settings 135%, light login/settings, About and AMD PNGs using view_image",
      "environment": "Actual software/GPU Slint pixels, synthetic fixture accounts only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/*.png as individually listed in this report"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open arch-wgpu-software.png with view_image and inspect actual installed-package render",
      "environment": "Owned Arch container, synthetic scene, CPU Vulkan explicitly identified",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/arch-wgpu-software.png"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Real Rust API/auth/realtime/two-client media and clean-VM installer tests: NOT RUN",
      "environment": "Rust network/media/updater migration is not implemented at this checkpoint",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/migration/requirements-map.md",
      "reason": "UI/build checkpoint does not implement those flows; no hardware devices or production used"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Physical AMD/Intel, native Wayland portal and real two-client media tests: NOT RUN",
      "environment": "Isolated container has no physical graphics/media/display devices",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/migration/slint-rust-plan.md",
      "reason": "No physical devices passed through; media/portal flows remain separate migration tasks"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "client.yml rust-windows: Rust matrix passed; package.py failed before UTF-8 fix; artifact upload failed",
      "environment": "GitHub Actions",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/37158029682/job/111305434368",
      "reason": "Observed UnicodeDecodeError and artifact storage quota; local explicit UTF-8 package regression now passes. This CI run tested b07b044 before the fix.",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37158029682"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "client.yml rust-arch: bash scripts/verify-arch.sh passed, artifact upload failed",
      "environment": "GitHub Actions",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/37158029682/job/111305434282",
      "reason": "Actual build/test/install/render/uninstall completed; Artifact storage quota has been hit blocked upload.",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37158029682"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node node_modules/eslint/bin/eslint.js . --max-warnings=0; node node_modules/prettier/bin/prettier.cjs --check .",
      "environment": "client directory; Windows Node 22.16.0; read-only existing dependency junction; Rust native source checked separately by Clippy",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/slint-rust-migration.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-package-ansi.json -- python -X utf8=0 scripts/package.py windows",
      "environment": "Windows ANSI locale, Python UTF-8 mode explicitly disabled; actual cargo metadata and real zip",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "slint-rust/windows-package-ansi.json"
    }
  ],
  "limitations": [
    "This is an incremental migration checkpoint, not native feature parity or an MVP release.",
    "No Intel hardware, Linux physical AMD/Intel, Direct3D runtime, real API/media, host-device, Wayland portal, clean Windows VM or full OS DPI/accessibility acceptance is claimed.",
    "Local process evidence is not hosted CI authority. Static-CRT packaging passed; live CI state is recorded after the draft is pushed.",
    "Clock preference/formatter and generic focus/modal handling are verified; application-wide timestamps, IME, PTT and profile/avatars need the remaining Rust feature paths.",
    "No production changes, automatic merge, updater publication or legacy-client deletion occurred."
  ]
}
```

Next small task: P3-01, transfer the existing exact login/register/session contract
and bootstrap paths to a Rust worker, with isolated backend and session tests.

## Local build artifacts

| Platform | Artifact                                                                               |    Bytes | SHA-256                                                            |
| -------- | -------------------------------------------------------------------------------------- | -------: | ------------------------------------------------------------------ |
| Windows  | `client/native/artifacts/distribution/windows/OrbitChat-Rust-0.1.0-windows-x86_64.zip` | 13469518 | `afce63623fd5f5358997792fa9cdef6a92cfe9c641f99a9de71252c11dd5c776` |
| Arch     | `client/native/artifacts/distribution/arch/orbitchat-rust-0.1.0-1-x86_64.pkg.tar.zst`  | 12975116 | `cd3d8077f802596316df62cbbf8fd1ca1b75fdc0b5a672ea49ca8bf358335dda` |

Native code and theme checkpoint commit: `7d442d7`. Packaging/CI and archived requirements follow in a separate commit. React ESLint/Prettier exclude the native subtree: Cargo/Clippy checks the active Rust code, while copied Node source is explicitly preserved reference. Active legacy source/tests remain checked; local legacy lint and formatting checks both exited 0.

## Hosted CI follow-up

Draft PR: https://github.com/socir9/OrbitChat/pull/121. Client run: https://github.com/socir9/OrbitChat/actions/runs/37158029682, source b07b044. Both native jobs finished with failure; they are not reported as green.

- Native Arch completed build/test/package/install/render/uninstall, then upload failed with `Artifact storage quota has been hit`.
- Native Windows completed the Rust feature matrix, then package export failed with `UnicodeDecodeError` because Python decoded Cargo UTF-8 metadata using the Windows ANSI code page. The subprocess now explicitly uses UTF-8. The same real package command with Python UTF-8 mode disabled failed before and passed after the fix locally; the extracted final binary passed again. Upload also encountered the storage quota.
- Existing Windows quality has separate updater staging/version-floor failures (`Application data directory is redirected`); those files are unchanged from integration. This is not attributed to the quota.
- Existing artifacts/evidence were preserved. No destructive quota cleanup, billing change, test skip or automatic merge was performed.

The earlier hosted NOT RUN entries represented report preparation before the PR event. The completed run status is captured here and in the updated structured entries.
