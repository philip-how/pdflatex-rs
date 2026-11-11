#!/usr/bin/env python3
"""Convert the CFF-flavoured Latin Modern OpenType fonts to TrueType.

Our PDF backend embeds TrueType (glyf) fonts.  Keeping the conversion in the
repository makes the generated assets reproducible:

    PYTHONPATH=/path/to/fonttools python3 legacy/tools/convert_fonts.py SRC OUT

Requires fontTools (pure Python).  Outlines are converted with cu2qu; hinting is
intentionally dropped (PDF renderers rasterise at device resolution).
"""
import os
import sys
from fontTools.ttLib import TTFont, newTable
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.ttGlyphPen import TTGlyphPen


def otf_to_ttf(src, dst):
    font = TTFont(src)
    glyph_order = font.getGlyphOrder()
    glyph_set = font.getGlyphSet()

    glyf = newTable("glyf")
    glyf.glyphOrder = glyph_order
    glyf.glyphs = {}
    for name in glyph_order:
        pen = TTGlyphPen(glyph_set)
        cu2qu = Cu2QuPen(pen, max_err=1.0, reverse_direction=True)
        glyph_set[name].draw(cu2qu)
        glyf[name] = pen.glyph()

    font["glyf"] = glyf
    # maxp must become version 1.0 for TrueType outlines.
    maxp = font["maxp"]
    maxp.tableVersion = 0x00010000
    maxp.maxZones = 1
    maxp.maxTwilightPoints = 0
    maxp.maxStorage = 0
    maxp.maxFunctionDefs = 0
    maxp.maxInstructionDefs = 0
    maxp.maxStackElements = 0
    maxp.maxSizeOfInstructions = 0
    maxp.maxComponentElements = max(
        (len(getattr(g, "components", [])) for g in glyf.glyphs.values()), default=0
    )
    maxp.maxComponentDepth = max(
        (getattr(g, "componentDepth", 0) for g in glyf.glyphs.values()), default=0
    )
    loca = newTable("loca")
    font["loca"] = loca
    font["head"].indexToLocFormat = 0
    font["head"].glyphDataFormat = 0
    # post format 3 keeps the file small and avoids a glyph-name table; the PDF
    # backend addresses glyphs by GID, never by name.
    post = font["post"]
    post.formatType = 3.0
    post.glyphOrder = None
    if "CFF " in font:
        del font["CFF "]
    font.sfntVersion = "\000\001\000\000"
    # Layout tables are needed by the shaping engine.  The PDF font subsetter
    # drops them again before embedding.
    if "FFTM" in font:
        del font["FFTM"]
    font.save(dst)
    print(f"{os.path.basename(src)} -> {os.path.basename(dst)} ({os.path.getsize(dst)} bytes)")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print(__doc__)
        raise SystemExit(2)
    otf_to_ttf(sys.argv[1], sys.argv[2])
