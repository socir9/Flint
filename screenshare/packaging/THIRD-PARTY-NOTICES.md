# ScreenShare dependency notices

ScreenShare uses Rust, Slint and the dependencies resolved by the packaged
Cargo.lock. The packaging tool copies available upstream license/notice files
and records each resolved package's declared license in licenses/inventory.json.
The repository LICENSE applies to the OrbitChat-derived backend transport and
audited updater components. The package's ScreenShare and orbitchat entrypoints
contain identical bytes; the latter preserves the existing signed update protocol.

Review licenses/inventory.json and upstream notices for the actual release.
This file does not claim that declared license metadata is a legal review.

When Windows FFmpeg tools are bundled, licenses/ffmpeg contains the actual
distribution's upstream LICENSE, README, distribution license and verification
references. The bundle includes exactly ffmpeg.exe, ffplay.exe and ffprobe.exe;
their bytes are covered by the package inventory and signed update manifest.
