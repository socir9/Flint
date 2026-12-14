"""Extract the supplied COLRv0 artwork into renderer-independent SVGs.

Build-time only: requires fonttools and uharfbuzz, no runtime dependency.
Uses bundled font/catalog; does not fetch data or access a host GUI/device.
"""
import json
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.boundsPen import BoundsPen
import uharfbuzz as hb

ROOT = Path(__file__).resolve().parents[1]


def main():
    font_bytes = (ROOT / "ui/fonts/TwemojiMozilla.ttf").read_bytes()
    font = TTFont(ROOT / "ui/fonts/TwemojiMozilla.ttf")
    glyph_set = font.getGlyphSet()
    order = font.getGlyphOrder()
    layers = font["COLR"].ColorLayers
    palette = font["CPAL"].palettes[0]
    shaper = hb.Font(hb.Face(font_bytes))
    entries = json.loads((ROOT / "ui/emoji-catalog.json").read_text(encoding="utf-8"))
    sequences = set()
    for entry in entries:
        sequences.add(entry["glyph"])
        if entry["tone"]:
            for tone in range(1, 6):
                sequences.add(entry["glyph"][0] + chr(0x1F3FA + tone) + entry["glyph"][1:].replace("\ufe0f", ""))
    # Symbols used by the category/tone controls.
    sequences.update(["😀", "👋", "🐻", "🍔", "⚽", "🚗", "💡", "♥", "⚑"])
    result = {}
    missing = []
    for text in sorted(sequences):
        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        hb.shape(shaper, buffer)
        paths = []
        bounds = []
        offset = 0
        valid = True
        for info, position in zip(buffer.glyph_infos, buffer.glyph_positions):
            if info.codepoint == 0:
                valid = False
                break
            name = order[info.codepoint]
            for layer in layers.get(name, []):
                pen = SVGPathPen(glyph_set)
                glyph_set[layer.name].draw(pen)
                shape = pen.getCommands()
                if not shape:
                    continue
                extent = BoundsPen(glyph_set)
                glyph_set[layer.name].draw(extent)
                if extent.bounds:
                    x0, y0, x1, y1 = extent.bounds
                    bounds.append((x0 + offset, y0, x1 + offset, y1))
                color = palette[layer.colorID] if layer.colorID < len(palette) else None
                fill = f"#{color.red:02x}{color.green:02x}{color.blue:02x}" if color else "#ffffff"
                alpha = color.alpha / 255 if color else 1
                paths.append(f'<path transform="translate({offset} 0)" fill="{fill}" fill-opacity="{alpha:g}" d="{shape}"/>')
            offset += position.x_advance
        if not valid or not bounds:
            missing.append(text)
            continue
        x0 = min(b[0] for b in bounds)
        y0 = min(b[1] for b in bounds)
        x1 = max(b[2] for b in bounds)
        y1 = max(b[3] for b in bounds)
        result[text] = f'<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="{x0:g} {-y1:g} {x1-x0:g} {y1-y0:g}"><g transform="scale(1 -1)">' + ''.join(paths) + '</g></svg>'
    output = ROOT / "ui/emoji-svg.json"
    output.write_text(json.dumps(result, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(json.dumps({"svg_sequences": len(result), "missing_sequences": len(missing), "bytes": output.stat().st_size}))
    if missing:
        print("Font does not contain all requested sequences; outline fallback remains available.")


if __name__ == "__main__":
    main()
