# Flint direct Wayland capture and independent call volume

Active Niri and Hyprland outputs now appear in Settings. A named monitor or
"Both (all monitors)" starts a direct `wf-recorder` capture without another
picker; multiple outputs are composed into one call stream. Saved connector
names from older preferences are accepted. Call voice and remote screen audio
are decoded to separate PipeWire players, scaled by their respective live
sliders, and labelled with their percentages.

The desktop compatibility check used the `integration` branch's unchanged
backend, chat, login, and unrelated UI files alongside these changes. The
existing media zoom and scrolling fixes were included because the branch's
`ScrollView` code generated an unavailable `NativeScrollView` on this Linux
build. Server code and the signaling contract were not changed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"LK_CUSTOM_WEBRTC=/home/blender/Downloads/screenshare/integration-work/webrtc-sdk/linux-x64-release CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/home/blender/Downloads/screenshare/integration-work/OrbitChat-integration/screenshare/target DISABLE_TELEMETRY=1 cargo check --locked --offline --manifest-path /tmp/flint-branch-compat/screenshare/Cargo.toml -p screenshare --lib --bin screenshare","environment":"Arch Linux, headless branch-compatibility overlay","result":"PASS","source":"self-reported","artifact":"terminal exit 0"},
    {"platform":"Linux","kind":"automated","area":"client","command":"LK_CUSTOM_WEBRTC=/home/blender/Downloads/screenshare/integration-work/webrtc-sdk/linux-x64-release CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/home/blender/Downloads/screenshare/integration-work/OrbitChat-integration/screenshare/target DISABLE_TELEMETRY=1 cargo test --locked --offline --manifest-path /tmp/flint-branch-compat/screenshare/Cargo.toml -p screenshare --lib -- --skip network::api","environment":"Arch Linux, headless branch-compatibility overlay with synthetic media","result":"PASS","source":"self-reported","artifact":"36 passed, 2 ignored; terminal exit 0"},
    {"platform":"Linux","kind":"automated","area":"client","command":"LK_CUSTOM_WEBRTC=/home/blender/Downloads/screenshare/integration-work/webrtc-sdk/linux-x64-release CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/home/blender/Downloads/screenshare/integration-work/OrbitChat-integration/screenshare/target DISABLE_TELEMETRY=1 cargo test --locked --offline --manifest-path /tmp/flint-branch-compat/screenshare/Cargo.toml -p screenshare --test live_volume --test emoji-rendering --test settings_scroll --test ui_layout","environment":"Arch Linux, headless Slint software renderer","result":"PASS","source":"self-reported","artifact":"36 passed across selected tests; terminal exit 0"},
    {"platform":"Linux","kind":"automated","area":"client","command":"LK_CUSTOM_WEBRTC=/home/blender/Downloads/screenshare/integration-work/webrtc-sdk/linux-x64-release CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=/home/blender/Downloads/screenshare/integration-work/OrbitChat-integration/screenshare/target DISABLE_TELEMETRY=1 cargo test --locked --offline --manifest-path /tmp/flint-branch-compat/screenshare/Cargo.toml -p screenshare --test gui_zip_ui --test chat-history-scroll --test call-feedback","environment":"Arch Linux, headless Slint software renderer","result":"PASS","source":"self-reported","artifact":"7 passed across selected tests; terminal exit 0"},
    {"platform":"Linux","kind":"automated","area":"client","command":"CARGO_NET_OFFLINE=true DISABLE_TELEMETRY=1 python screenshare/scripts/package-arch.py --input screenshare/dist/local-flint-20261015-153621/runtime --output screenshare/dist/local-flint-20261015-153621/push-package --with-updater-bridge","environment":"Arch Linux, staged optimized desktop runtime","result":"PASS","source":"self-reported","artifact":"flint-chat 0.2.23-15 and updater-bridge packages built; terminal exit 0"},
    {"platform":"Linux","kind":"manual","area":"client","command":"Live capture of a selected output and both outputs; adjust voice/screen playback against a remote peer","environment":"Niri/Hyprland desktop with real monitor and PipeWire devices","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"Headless workspace rules prohibit host screen and audio capture"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test -p screenshare --lib","environment":"Windows runner","result":"NOT RUN","source":"self-reported","artifact":"none — not run","reason":"Change targets Linux Wayland/PipeWire and no Windows runner is available"}
  ],
  "limitations": ["Real monitor capture and call playback need desktop acceptance; this report does not establish CI or production-server results."]
}
```
