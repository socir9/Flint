"""Regenerate the bundled larger chat-only emoji face; requires fontTools."""
from pathlib import Path
from fontTools.ttLib import TTFont

root = Path(__file__).resolve().parents[1]
font = TTFont(root / "ui/fonts/TwemojiMozilla.ttf")
font["head"].unitsPerEm = 400
names = {1: "Flint Chat Emoji", 2: "Regular", 3: "Flint Chat Emoji Regular 1.0",
         4: "Flint Chat Emoji", 6: "FlintChatEmoji-Regular",
         16: "Flint Chat Emoji", 17: "Regular"}
for record in font["name"].names:
    if record.nameID in names:
        record.string = names[record.nameID].encode(record.getEncoding())
font.save(root / "ui/fonts/FlintChatEmoji.ttf")
