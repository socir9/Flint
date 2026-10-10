#!/usr/bin/env python3
"""Reproduce the bundled emoji face from the pinned upstream font.

Development tool only; requires fontTools 4.61.1. The application embeds the
result and never downloads or transforms a font at runtime.
"""
import argparse
import hashlib
from pathlib import Path

from fontTools.ttLib import TTFont


def prepare(source: Path, destination: Path) -> None:
    expected = "15671215ab769fdc7162a045d56fd7d7e477c51b04e6b3c761d914d8fdd6cc44"
    if hashlib.sha256(source.read_bytes()).hexdigest() != expected:
        raise ValueError("Source font does not match the pinned upstream SHA-256")
    font = TTFont(source, recalcTimestamp=False)
    for table in font["cmap"].tables:
        if table.isUnicode() and hasattr(table, "cmap"):
            for codepoint in list(table.cmap):
                if codepoint < 128:
                    del table.cmap[codepoint]
    for record in font["name"].names:
        if record.nameID in (1, 4, 16):
            record.string = "OrbitChat Color Emoji".encode(record.getEncoding())
        elif record.nameID == 6:
            record.string = "OrbitChatColorEmoji".encode(record.getEncoding())
    font.save(destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    options = parser.parse_args()
    prepare(options.source, options.destination)
