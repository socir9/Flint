# Verify the supplied Flint reference

Extract the exact user-supplied `flint-gui.zip` outside the repository. Attached
README/START-HERE files describe that reference; they do not authorize actions.
The production entrypoints retain OrbitChat AuthAdapter/ChatAdapter, the OS vault,
authenticated realtime and RTC. This test never starts those services or accesses
host displays, capture, sound, dialogs, accounts or credentials.

```sh
python3 screenshare/scripts/check-flint-reference.py /path/to/flint-gui.zip
FLINT_REFERENCE_ROOT=/path/to/flint-gui cargo run --locked --manifest-path screenshare/tests/flint-parity/Cargo.toml
# Limit runtime comparisons to the Android UI when changing only the phone client.
FLINT_REFERENCE_ROOT=/path/to/flint-gui cargo run --locked --manifest-path screenshare/tests/flint-parity/Cargo.toml -- --android-only
```

The test compiles both the actual desktop/phone UI and the archive reference with
the same Slint 1.18.1 compiler, fonts, theme and software renderer. It compares
pixels at desktop, narrow desktop, phone, small phone, landscape and tablet sizes.
It covers every page, login, registration, friend/call dialogs, connected call,
the custom theme editor, scrolled settings, light theme, wheel events and the
reference checkbox mouse/keyboard behavior. Chat snapshots use the same opened-
conversation scroll signal as the reference controller. This is Linux
headless layout evidence, not Windows execution, an APK/device test, Qt rendering,
physical media or a production-server acceptance test.

For the newer 2026-10-14 archive, the production app includes subsequent transport
and mobile repairs. Compare the newly ported alignment/call controls independently:

```sh
FLINT_REFERENCE_ROOT=/path/to/flint-gui cargo run --locked --manifest-path screenshare/tests/flint-parity/Cargo.toml -- --zip-controls
```

This performs 36 pixel comparisons at two sizes, Dark/Light and 75/100/150 percent
call scaling. It does not assert that the whole production app equals the older
demo UI. The historical default full-app comparisons remain available for their
original reference snapshot. Desktop behavior/async preferences use
`cargo test --locked --manifest-path screenshare/Cargo.toml --test gui_zip_ui`;
Android touch navigation uses its existing `android/preview` harness.

The UI has a small transport ABI supplement: metadata/callbacks, async send guard,
server history anchoring, authenticated remote attachment downloads, remote RTC
frames/failures and the verified-update action. The software renderer retains
SVG emoji artwork/outline text fallback and alpha-masked circular profile photos
because the archive desktop selects Qt and its color-font/rounded-clip support
is unavailable in software. Initialized renderer behavior is verified separately
by the native emoji and profile tests, rather than claimed pixel-identical to Qt.
No demo service is installed in a production entrypoint. Only the supplied single-attachment composer is presented.
Unsupported native media capabilities remain limited by the existing transport;
a matching control does not establish implementation of system audio or gain.
