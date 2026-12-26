"""Adapts the Alegreya fonts for cards and writes them to data/fonts. Needs fontTools.
Numbers become as tall as capitals, and words stand a little further apart for small sizes.

    python make_fonts.py <folder with the original Alegreya-Regular, -Bold and -Italic .ttf files> <NotoSerifCJK-Regular.ttc>

Run it only to change the fonts: the results are already in data/fonts. The license (OFL.txt)
allows changed versions, and Alegreya reserves no font name.
"""
import sys
from pathlib import Path

from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._g_l_y_f import Glyph

SYMBOL = 0xE000  # a blank letter that keeps the place of a mana symbol, the same as in typeset.rs
STAR = 0x2217  # "*" at the height of a number, for power and toughness

out = Path(__file__).parent.parent / "data/fonts"
for style in "Regular", "Bold", "Italic":
    font = TTFont(Path(sys.argv[1]) / f"Alegreya-{style}.ttf")
    glyphs, widths = font["glyf"], font["hmtx"]

    star = glyphs["asterisk"].__class__()
    star.__dict__.update({k: v for k, v in glyphs["asterisk"].__dict__.items() if k != "coordinates"})
    star.coordinates = glyphs["asterisk"].coordinates.copy()
    star.coordinates.translate((0, (glyphs["one.lf"].yMax - glyphs["asterisk"].yMin - glyphs["asterisk"].yMax) // 2))
    font.setGlyphOrder(font.getGlyphOrder() + ["manasymbol", "star"])
    glyphs["manasymbol"], widths["manasymbol"] = Glyph(), (960, 0)
    glyphs["star"], widths["star"] = star, widths["asterisk"]

    for space in "space", "uni00A0":
        widths[space] = (widths[space][0] + 28, 0)

    digits = "zero one two three four five six seven eight nine".split()
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap |= {ord("0") + i: f"{name}.lf" for i, name in enumerate(digits)}
            table.cmap |= {SYMBOL: "manasymbol", STAR: "star"}
    if style == "Regular":  # the only artist whose name isn't in Latin letters
        noto = TTFont(sys.argv[2], fontNumber=0)
        for letter in "林玄泰":
            source, name, pen = noto.getBestCmap()[ord(letter)], f"uni{ord(letter):04X}", TTGlyphPen(None)
            noto.getGlyphSet()[source].draw(Cu2QuPen(pen, max_err=1, reverse_direction=True))
            font.setGlyphOrder(font.getGlyphOrder() + [name])
            glyphs[name], widths[name] = pen.glyph(), noto["hmtx"][source]
            for table in font["cmap"].tables:
                if table.isUnicode():
                    table.cmap[ord(letter)] = name

    for name in font["name"].names:
        if name.nameID == 5:
            name.string = name.toUnicode() + "; numbers and symbols changed for Magic Table"
    font.save(out / f"Alegreya-{style}.ttf")
