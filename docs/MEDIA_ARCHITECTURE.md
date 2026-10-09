# Media architecture

LiveKit Server is the SFU/media plane. The API authorizes membership and issues
time/room/scoped tokens. Rust owns the LiveKit SDK and native GStreamer playback,
recording and lifecycle; Slint owns the native controls. No browser capture or
Electron media runtime is used.

Automated tests use owned synthetic PCM/video and actual transport/frame assertions.
Headless rendering and isolated desktop-protocol fixtures do not validate physical
microphones, cameras, GPU drivers or host Wayland consent. Hardware acceptance is
separately documented and measured.
