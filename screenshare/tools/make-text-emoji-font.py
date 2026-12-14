"""Build the outline fallback with ordinary text spacing; requires fonttools.

Only the space advance and family names differ from the pinned Noto Emoji font.
SIL OFL attribution is retained; the modified face has its own Flint name.
"""
from pathlib import Path
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parents[1]
font = TTFont(root / "ui/fonts/NotoEmoji.ttf")
space = font.getBestCmap()[0x20]
advance, bearing = font["hmtx"].metrics[space]
font["hmtx"].metrics[space] = (font["head"].unitsPerEm // 4, bearing)
names = {1: "Flint Text Emoji", 2: "Regular", 3: "Flint Text Emoji Regular 1.0",
         4: "Flint Text Emoji", 6: "FlintTextEmoji-Regular",
         16: "Flint Text Emoji", 17: "Regular"}
for record in font["name"].names:
    if record.nameID in names:
        record.string = names[record.nameID].encode(record.getEncoding())
font.save(root / "ui/fonts/FlintTextEmoji.ttf")
print("Outline fallback generated with proportional text spacing.")
