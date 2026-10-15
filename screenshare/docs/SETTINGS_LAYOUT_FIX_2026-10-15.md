# Responsive Settings and sound-card overlap fix

Base: integration `586b0bc5bbe5badd7acd01042472e127a3b40f9f`.

Desktop Settings capped its content at 660px even in a maximized window. The sound cards on both clients still used the old absolute y=3942, placing them over Audio/Camera; desktop also omitted the sidebar-image-height offset. Settings now uses the available viewport width with existing margins. Sound cards flow in a VerticalLayout after their own section description; reset/status follow that layout. Desktop sidebar-image height uses the actual available width including the scrollbar gutter. Chat, navigation widgets, colors, assets and unrelated interactions are unchanged from the requested integration source.

The existing Android software preview can compile the actual desktop UI for the same focused regression; the default mobile preview entry point is retained. Seven sizes failed before and passed after: desktop 1600x1000, 1100x740, 720x560; Android 360x780, 390x844, 844x390, 800x1200. Assertions inspect rendered card backgrounds at the viewport right side and below Camera, retaining before/after images. Existing default phone/landscape/tablet pages and touch navigation also passed. Initial fixture and intermediate compile failures are retained separately.

Safe rendered examples: `I:/OrbitChat-cache/reports/flint-settings-layout/after-desktop/settings-1100-740-sounds.png` and `after-android/settings-360-780-sounds.png`. Real user-window captures from Computer Use stay outside Git under the separate diagnostic directory; they are not PR artifacts.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\before-desktop.json",
      "reason": "Initial preview-fixture compilation failed because the renderer callback returned a value instead of unit; fixture corrected."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\before-desktop-render.json",
      "reason": "Initial fixture execution lacked the opt-in snapshots directory; rerun with the existing --snapshots runner option."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\before-desktop-snap.json",
      "reason": "Expected regression: all three desktop sizes detected missing full-width cards and/or misplaced sound cards."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\before-android.json",
      "reason": "Expected regression: all four Android sizes detected misplaced sound cards; landscape/tablet also failed full width."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\after-desktop.json",
      "reason": "Intermediate Slint compile rejected an ID outside a conditional component scope; corrected to the measured available card width."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\after-desktop-render.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"settings-layout\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\after-android.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\"]",
      "environment": "Local Windows process; real Slint UI with software renderer, owned fixtures, no host media/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-settings-layout\\android-preview-default.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Native Linux build and GUI verification",
      "environment": "Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Localized Slint layout verified via portable software renderer on Windows; no Linux release requested for this code fix."
    }
  ],
  "limitations": [
    "No new Windows installer, Android APK or updater publication in this patch; installed 0.2.24 is still the pre-fix client.",
    "No physical Android or new installed GUI acceptance. Four real Android UI sizes and default touch-navigation fixture passed on Windows.",
    "Hosted Actions are separate; no workflow_dispatch was invoked."
  ]
}
```
