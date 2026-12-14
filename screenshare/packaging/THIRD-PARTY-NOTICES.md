# Flint dependency notices

Flint uses Rust, Slint and the dependencies resolved by the packaged
Cargo.lock. The packaging tool copies available upstream license/notice files
and records each resolved package's declared license in licenses/inventory.json.
Windows includes those dependency notices in licenses/dependencies.zip,
organized by package name and version. Arch keeps the same directories
under licenses/.
The repository LICENSE applies to the OrbitChat-derived backend transport and
audited updater components. The package's ScreenShare and orbitchat entrypoints
contain identical bytes; the latter preserves the existing signed update protocol.

Review licenses/inventory.json and upstream notices for the actual release.
This file does not claim that declared license metadata is a legal review.

The embedded Unicode emoji catalog, Twemoji Mozilla font and derived Flint Chat
Emoji face retain their attribution and MIT, Apache 2.0 and CC BY 4.0 texts in
`licenses/ui/emoji-catalog-LICENSE.txt` and `licenses/ui/emoji-fonts-LICENSE.txt`.
The color SVGs are extracted from the supplied font with those same licenses.
The Noto Emoji outline fallback retains its SIL OFL 1.1 text and pinned upstream
provenance in `licenses/ui/NotoEmoji-OFL.txt` and `NotoEmoji-provenance.json`.
The bundled Flint UI static faces are derived from Inter under SIL OFL 1.1;
its license is included at `licenses/ui/Inter-OFL.txt`.

When Windows FFmpeg tools are bundled, licenses/ffmpeg contains the actual
distribution's upstream LICENSE, README, distribution license and verification
references. The bundle includes exactly ffmpeg.exe, ffplay.exe and ffprobe.exe;
their bytes are covered by the package inventory and signed update manifest.

The modified Flint Text Emoji fallback changes the upstream space advance and
family names only; its Noto Emoji source and SIL OFL 1.1 attribution are retained.
