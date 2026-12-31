"""Make the kana font of the drawings from the window's (made by
crates/paw-gui/fonts/kana.py): the same outlines, widths and names with a CFF
table, because ttf-parser draws no CFF2 table that has no variations.

  nix shell --impure --expr 'with import <nixpkgs> {}; python3.withPackages (p: [ p.fonttools ])' \\
    -c python3 kana.py ../../paw-gui/fonts/NotoSansJP-Kana.otf NotoSansJP-Kana.otf"""
import sys
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.ttLib import TTFont

source, out = sys.argv[1], sys.argv[2]
font = TTFont(source, recalcTimestamp=False)
shapes, widths = font.getGlyphSet(), font['hmtx']
names = {old: '.notdef' if i == 0 else f'g{i}' for i, old in enumerate(font.getGlyphOrder())}
strings = {}
for old, new in names.items():
    pen = T2CharStringPen(widths[old][0], None)
    shapes[old].draw(pen)
    strings[new] = pen.getCharString()

made = FontBuilder(font['head'].unitsPerEm, isTTF=False)
made.setupGlyphOrder(list(names.values()))
made.setupCharacterMap({code: names[old] for code, old in font.getBestCmap().items()})
made.setupCFF('NotoSansJP-Kana', {}, strings, {})
made.setupHorizontalMetrics({new: widths[old] for old, new in names.items()})
made.setupHorizontalHeader(ascent=font['hhea'].ascent, descent=font['hhea'].descent)
made.setupPost(keepGlyphNames=False)
made.font['name'], made.font['OS/2'] = font['name'], font['OS/2']
made.font['head'].created = made.font['head'].modified = font['head'].modified
made.font.recalcTimestamp = False
made.save(out)
print(out, len(names), 'glyphs')
