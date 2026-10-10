# OrbitChat native dependency notices

OrbitChat's existing proprietary license is preserved. The executable uses Rust and Slint with native libraries for GPU and multimedia; it has no Node/Electron/browser runtime dependency. The authenticated API, session management, WebSocket and native media integrations are Rust code. Native update distribution uses the public trust configured at build time.

Slint 1.18.1 and its internal libraries offer `LicenseRef-Slint-Royalty-free-2.0` as an alternative to GPL/commercial terms for desktop applications. The real `AboutSlint` widget is accessible through Appearance and preferences → About OrbitChat. The applicable license text is included with the package. No change to OrbitChat's own license is implied.

FemtoVG, WGPU, their GPU/OS adapters and the remaining Rust dependencies have their declared license expressions and distributed license/notice files exported to the dependency-license inventory in each built package. Slint's standard widget graphics are embedded during compilation. Both platforms include pinned Inter, Noto Emoji and Noto Sans JP fonts with their OFL notices and source provenance. Arch also declares fontconfig and system font dependencies. LiveKit Rust 0.9.3/libwebrtc 0.3.50 are linked into the binary; their native third-party LICENSE.md is included. GStreamer supplies recording/playback/capture through Rust bindings. Hardware encoding is not claimed.

The independent Rust updater helper is included beside the client. It uses Ed25519 signed metadata and public trust embedded at build time; the release profile records the configured feed and public keys. Its own dependency notices are part of the same inventory. It does not require Slint, GStreamer or a JavaScript runtime. Modified portable installation files remain usable by the client; automatic replacement fails closed until the operator resolves the installation inventory.

The Windows package bundles 29 selected GStreamer 1.28.7 plugins whose actual reported licenses are checked during packaging, plus only the transitive PE DLL dependencies and required Microsoft VC runtime from the existing redistributable directory. GPL/restricted GStreamer wheel groups are excluded. The plugin/hash inventory, upstream GStreamer COPYING/AUTHORS files and source-access references are included. LGPL libraries remain dynamically replaceable. Arch resolves native multimedia libraries through the declared pacman dependencies; the executable does not bundle Linux system codecs.

Codec playback depends on the actual installed/bundled plugins and OS media support. Acceptance includes synthetic Ogg/Opus, VP8/WebM, VP9/MP4 and actual H.264/MP4 decoding. Windows adds OpenH264 and libav under the unchanged reported-license gate; Arch declares gst-libav for software decoding. Recorded execution results are in the current verification report. Ordinary attachments accept arbitrary file bytes as opaque downloads where media inspection does not apply. Antivirus scanning is disabled by the operator-requested server policy; unscanned files are labelled accordingly. See `docs/architecture/media-playback.md` for boundaries and primary sources.

Official Slint terms: https://slint.dev/terms-and-conditions

The process/export inventory documents the resolved Cargo graph. It is not an independent legal audit or a claim that every target-specific optional dependency is active at runtime.


The color emoji picker bundles 601 Noto Emoji 2D SVG artworks from googlefonts/noto-emoji revision e20cbc2bbec1926686be9f9bee7d1d2cfa1fea0e, under Apache-2.0, with Unicode17.0 catalog metadata under Unicode-3.0. Artwork notices, both licenses, source URLs and individual hashes are included under licenses/NotoEmojiArtwork. No emoji asset is fetched by the application at runtime.

Message text also embeds a derivative of Noto Color Emoji from the same pinned revision, under
the SIL Open Font License 1.1. Its font, license and SHA-256 provenance are in
`assets/fonts/NotoColorEmoji*`. The modified family is OrbitChat Color Emoji;
ASCII cmap entries are removed so ordinary text uses Inter. The reproducible
transformation is `scripts/prepare-color-emoji.py`. FemtoVG/WGPU uses its color glyphs; the software
renderer retains Noto Emoji outlines because it does not render bitmap fonts.

The incoming-call sound is the operator-provided audio track converted to PCM WAV. Its provenance is recorded under licenses/OrbitChatSounds; no third-party authorship or public license for the supplied recording is asserted. The notification chime is generated specifically for OrbitChat.
