# Native Rust media decisions

OrbitChat reuses its supplied Slint UI. Rust owns HTTPS/auth/cookies, realtime,
application state and multimedia. One crate is sufficient. Native C/C++ libraries
are dependencies; this is not a claim of a pure Rust codec implementation.

## Libraries and boundaries

- LiveKit Rust **0.9.3**, libwebrtc **0.3.50**, native prebuilt tag
  `webrtc-89d790b`: authenticated rooms, native audio, video publication and
  subscription, desktop capture. Microphone/camera/sharing start after user actions.
  Accepted-call replay cannot activate devices without an explicit current attempt.
- GStreamer Rust bindings **0.25.4** (minimum C API 1.24): native Ogg/Opus
  recording, finalized files, PCM local monitor, audio/video playback, real
  duration/position/seek/volume, camera frames. Windows libraries are official
  **1.28.7** archives from the upstream PyPI distribution, extracted without an
  installer. Arch uses the distro packages.
- Authorized attachments are fetched through the API, staged in private temporary
  files and removed on close/logout. No external media URL is executed or trusted.
  Image decoding is off the UI thread, bounded to 4096 pixels per dimension and
  64 MiB allocation. Thumbnail cache: 32 images at at most 256x256 RGBA.

API requests are bounded to six concurrent operations. JSON is capped at 4 MiB;
downloads/uploads at 100 MiB, with any lower backend limit still authoritative.
Epochs/cancellation prevent results from an old account entering the new UI.
WebSocket commands/events are bounded, cursors/IDs deduplicate replay. One latest
workspace/frame callback is scheduled for Slint instead of an unbounded update queue.
GStreamer video appsinks and native video streams retain at most two queued frames;
native PCM observation retains ten frames. At most sixteen Rust track observers
exist per call; unsubscribe cancels the corresponding observer, and close drains
the observer tasks. Rendering copies RGBA into supported Slint pixel buffers.
Zero-copy and hardware video encoding are not claimed.

## Supported paths and acceptance

Windows user-triggered capture uses WASAPI/Media Foundation and native libwebrtc
desktop capture. Linux camera capture uses V4L2; microphone/local playback use Pulse
compatibility. Wayland sharing selects the libwebrtc Generic portal/PipeWire path;
X11 uses the separate Screen/Window path. Missing source IDs and permanent capture
errors are surfaced. System audio sharing is not implemented. Platform device IDs
are persisted; missing devices produce a visible fallback/selection error. Refresh
enumerates changes on demand; full physical hotplug/preview acceptance is pending.

Synthetic verification uses dummy ADM, audiotestsrc/videotestsrc and fakesink.
It never opens a physical microphone, camera, speaker or screen. Real SDK rooms
carry synthetic PCM and changing decoded RGBA frames between two Rust clients.
Private finalized Ogg/Opus, MP4/VP9 and PNG flows use the unchanged disposable
backend, MinIO and LiveKit. Physical devices, native Wayland portal interaction,
Intel hardware and system notifications are separate NOT RUN acceptance entries.

GStreamer WebM playback works locally, but the current backend's `filetype.guess`
rejects the valid generated WebM at `uploads/{id}/complete` with
`content_type_mismatch`. No backend validation is weakened. End-to-end video uses
MP4/VP9 with I420 and vp9parse; the WebM detector issue is recorded for its owner.

## Distribution and licenses

Windows exports a plugin/license/SHA-256 inventory and computes the complete normal
and delay PE import closure. Only selected non-GPL plugins are bundled; Python
bindings, other plugin groups and development registries are omitted. Verification
extracts the complete ZIP and runs real UI/media checks with the SDK absent from
PATH. Native libwebrtc notices and upstream GStreamer COPYING/AUTHORS/source
references accompany the package. Arch declares system library/codecs and AMD/Intel
driver dependencies. OS codec availability is distinct from a tested decoder path.

The package inventory is an export of actual inputs, not an independent legal audit.
Native signed update distribution and a comparable OS RAM benchmark are pending;
the old sources remain review references until the broader acceptance gates pass.

Primary sources: [LiveKit Rust SDK](https://github.com/livekit/rust-sdks),
[PlatformAudio](https://docs.rs/livekit/0.9.3/livekit/platform_audio/index.html),
[GStreamer Windows distribution](https://gstreamer.freedesktop.org/documentation/installing/on-windows.html),
[GStreamer Rust](https://gitlab.freedesktop.org/gstreamer/gstreamer-rs),
[registry scan semantics](https://gstreamer.freedesktop.org/documentation/gstreamer/gstregistry.html#gst_registry_scan_path),
[Slint terms](https://slint.dev/terms-and-conditions).
