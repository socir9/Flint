# PR #121 native coverage and legacy retirement

The authoritative per-file/test/job inventory is
[rust-legacy-inventory-final.csv](rust-legacy-inventory-final.csv): 417 original
entries, required native software coverage and exact retain/remove decisions.
Retirement followed actual Windows and latest Linux debug/native API/Slint/WS/
media proof. Final repeated clean-SHA package matrices remain recorded separately
in [rust-final-coverage.md](rust-final-coverage.md).

259 obsolete physical runtime/test/config files were removed. Sixty historical
Electron golden images and three shared generated type files were relocated with
byte verification; their original hashes are preserved. Eighteen obsolete job
sections were replaced. Historical ignored artifacts/builds/Node caches, backend,
server tests, root contracts, production deployment and service infrastructure
were preserved.

| Old job                                              | Native replacement                                       | Required coverage                                                                                                                                |
| ---------------------------------------------------- | -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| arch-package                                         | rust-arch                                                | Cargo/Slint/pacman/install/start/dependency/uninstall; private desktop protocols and software WGPU                                               |
| renderer-e2e, electron-e2e                           | rust-windows + rust-arch                                 | Compiled UI/focus/epoch/account, actual owned API/WS/private media; obsolete browser IPC/CSP boundary removed with runtime                       |
| visual-two-account-linux, visual-two-account-windows | rust-arch, rust-windows                                  | Actual Slint/second native WS, private fixtures; final captured/opened PNGs at three sizes                                                       |
| linux-quality, windows-quality                       | rust-arch, rust-windows                                  | fmt/check/Clippy/workspace/Slint/security/updater and lightweight tooling                                                                        |
| windows-electron                                     | rust-windows                                             | Native dependency/portable start and auth/session/security tests                                                                                 |
| windows-media, linux-media                           | rust-windows, rust-arch                                  | Synthetic playback/finalization, actual private upload and LiveKit PCM/video plus two required lifecycle cases                                   |
| linux-gpu                                            | rust-arch                                                | Offscreen CPU Vulkan/WGPU explicitly identified as software; unavailable hardware is NOT RUN                                                     |
| windows-machine-evidence, linux-machine-evidence     | native-machine-evidence matrix                           | Exact process/job/source/provenance proof; publication failure remains separate                                                                  |
| windows-required, linux-required, release-ready      | native-machine-evidence + native jobs                    | Required native software results and separate package/evidence publication checks                                                                |
| package-installer, sign-installer                    | package-native; retained build-unsigned/sign-application | Credential-isolated signing of both fixed native EXEs, archive-origin binding and complete inventory refresh; actual certificate release NOT RUN |

Integration preserves Compose validation and replaces the obsolete renderer
reference runner with `verify-ci-backend.py`: real native HTTP/WS/private upload,
voice/video playback, authorization/moderation and actual SFU assertions. Backend,
server/contract/security workflows remain active. The client-only Compose test
fixtures now run the isolated native quality fixture; shared services are unchanged.

Retained groups have concrete purposes: `client/contracts/generated` and the
pinned generator preserve shared protocol types; `client/scripts` retains owned
Windows/storage fixtures and sanitizer rejection tests; verification documents
and archived goldens preserve history; the minimal npm manifest supports developer
tools only. The canonical application has no npm entry point or JS dependencies.

Only manual sensitivity/VAD (#122), detailed RTC statistics (#123) and content
preview (#124) are explicitly deferred. Compact original names/hashes/vectors
remain in `native/tests/reference`; these do not represent native PASS. Physical
input/output/camera, actual screen readers/IME and host portal consent remain
NOT RUN; the focused native portal route is retained without the Electron app.

External required-status/branch-protection settings and protected signing
certificate/environment rules are not verified by local software tests. Hosted
CI is not a validation source for this phase, and no workflow was dispatched or
retried to validate these changes. No merge or production action occurred.

The old quality jobs also ran numerical coverage and npm advisory gates. The
operator explicitly deferred quantitative native line/branch measurement and
historical85%/critical-branch thresholds to#125; these are NOT MEASURED, not an
equivalence claim. Required behavior tests remain. Shared rust-arch now replaces
the advisory requirement for both platforms using full unfiltered Cargo.lock
RustSec and both retained npm tool locks; see rust-advisory-audit.md.
