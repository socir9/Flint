# Embedded text and emoji fallback

`NotoEmoji.ttf` is the unmodified outline font from Google Fonts at commit
`8b0a1d0f5983c89bc2b93f1b5fb55f9e252744b5` (`ofl/notoemoji/NotoEmoji[wght].ttf`).
It is embedded in the native binary. Inter provides ordinary text and digits;
Noto Emoji provides outline emoji and Noto Sans JP provides CJK fallback. No host
font installer or network request is needed at application startup.

SHA-256: `de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551`.
The download was checked against the upstream Git blob as well as this SHA-256.
See `NotoEmoji-source.json` for the exact public source and file hashes.

Copyright 2013 Google LLC. SIL Open Font License 1.1 is preserved verbatim in
`NotoEmoji-OFL.txt` and is copied into both native packages. The font is not modified
or sold separately. The checked-in filename is shorter; its internal font name and
font data are unchanged.

The font sources and OFL notices for all three unmodified fonts are adjacent to
their TTF files. Rust verifies their pinned hashes in tests and copies their
notices into both packages. At startup, before threads or Slint exist, an owned
temporary directory exposes the embedded fonts through Slint's supported
`SLINT_DEFAULT_FONT` / `SLINT_FONT_PATH` primary/fallback chain. It is removed
when the process exits. No persistent user font configuration is modified.

The installed system color-emoji package did not render penguin, party and
skin-tone glyphs through the tested software path. `--verify-fonts` checks actual
Slint ink and distinct glyph images, and is also run from the extracted/installed
native package. A font being listed by the OS is not treated as rendering evidence.
