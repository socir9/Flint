# OrbitChat native dependency notices

OrbitChat's existing proprietary license is preserved. This package is a migration checkpoint; authentication, realtime, media and updater parity are not yet migrated to Rust.

Slint 1.18.1 and its internal libraries offer `LicenseRef-Slint-Royalty-free-2.0` as an alternative to GPL/commercial terms for desktop applications. The real `AboutSlint` widget is accessible through Appearance and preferences → About OrbitChat. The applicable license text is included with the package. No change to OrbitChat's own license is implied.

FemtoVG, WGPU, their GPU/OS adapters and the remaining Rust dependencies have their declared license expressions and distributed license/notice files exported to the dependency-license inventory in each built package. Slint's standard widget graphics are embedded during compilation. Windows uses installed OS fonts; the Arch package depends on fontconfig and Noto emoji fonts. No audio/video playback engine or LiveKit runtime is shipped at this checkpoint, and no hardware video encoding is claimed.

Official Slint terms: https://slint.dev/terms-and-conditions

The process/export inventory documents the resolved Cargo graph. It is not an independent legal audit or a claim that every target-specific optional dependency is active at runtime.
