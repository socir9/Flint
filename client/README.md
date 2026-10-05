# OrbitChat desktop client

Rust/Slint is the canonical desktop runtime. Application/session state, HTTP,
WebSocket, multimedia and updater behavior are implemented under `native/`.
Windows ZIP and Arch pacman packages require no Electron, React, Vite, Node,
browser media stack or application JavaScript.

Read [native build/runtime instructions](native/docs/RUST_CLIENT.md),
[local verification](docs/verification/rust-final-coverage.md),
[retirement decisions](docs/verification/rust-legacy-inventory-final.csv) and
[explicit follow-ups](docs/verification/rust-deferred-parity.md).

`package.json` contains development tooling only: shared contract generation,
YAML/static checks and formatting. It is not a client entry point. Generated
OpenAPI/realtime/permission types remain under `contracts/generated/`.

All validation for PR #121 is local. Use `native/scripts/native-cargo.ps1` and
`verify-windows-api.ps1` on Windows; controlled Arch Docker and
`native/scripts/run-arch-ci.py` on Linux. Do not direct tests at production or
host media/display devices. A clean final source can be repeated with
`native/scripts/run-local-matrix.py PLATFORM 1|2 --series NEW_DIRECTORY`.

Physical microphones, output devices, cameras, Intel/Linux GPU hardware, actual
screen readers/IME and host Wayland portal acceptance are reported separately;
headless/synthetic tests do not certify them. VAD/manual sensitivity (#122),
detailed RTC diagnostics (#123) and content previews (#124) are explicitly
deferred, with compact reference requirements retained.

Proprietary — All Rights Reserved. See the root `LICENSE`; bundled dependencies
retain their own notices and licenses.
