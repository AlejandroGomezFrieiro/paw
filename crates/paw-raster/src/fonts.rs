//! The fonts a drawing is drawn in, built into the program: three SMuFL
//! music fonts (Leland, Bravura, Petaluma, all under the SIL Open Font
//! License, licences beside them in `fonts/`) with their metadata, Edwin
//! for the text of printed music (the same license), and the window's own
//! Inter, JetBrains Mono and its kana (Noto Sans CJK JP cut down) for
//! the other text.
//!
//! The music fonts, their metadata and Edwin are MuseScore's copies (tag
//! v4.4.4, `fonts/<name>/`); the metadata is cut down to what engraving reads
//! (`engravingDefaults`, `glyphBBoxes`, `glyphsWithAnchors`), and SMuFL's
//! `glyphnames.json` to names and code points.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use paw_scene::paint::{MusicFont, TextFace};
use serde_json::Value;
use tiny_skia::{Path, PathBuilder, PathSegment, Rect};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// The outlines of glyphs read so far, by font and glyph (`None`: no outline).
type Outlines = HashMap<(Font, u16), Option<Arc<Path>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Font {
    Leland,
    Bravura,
    Petaluma,
    Sans,
    SansBold,
    Mono,
    MonoBold,
    Serif,
    SerifBold,
    SerifItalic,
    SerifBoldItalic,
    Kana,
}

const DATA: [&[u8]; 12] = [
    include_bytes!("../fonts/Leland.otf"),
    include_bytes!("../fonts/Bravura.otf"),
    include_bytes!("../fonts/Petaluma.otf"),
    include_bytes!("../../paw-gui/fonts/Inter-Regular.ttf"),
    include_bytes!("../../paw-gui/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../paw-gui/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../paw-gui/fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../fonts/Edwin-Roman.otf"),
    include_bytes!("../fonts/Edwin-Bold.otf"),
    include_bytes!("../fonts/Edwin-Italic.otf"),
    include_bytes!("../fonts/Edwin-BdIta.otf"),
    include_bytes!("../fonts/NotoSansJP-Kana.otf"),
];

const METADATA: [&str; 3] = [
    include_str!("../fonts/leland_metadata.json"),
    include_str!("../fonts/bravura_metadata.json"),
    include_str!("../fonts/petaluma_metadata.json"),
];

impl From<MusicFont> for Font {
    fn from(font: MusicFont) -> Font {
        match font {
            MusicFont::Leland => Font::Leland,
            MusicFont::Bravura => Font::Bravura,
            MusicFont::Petaluma => Font::Petaluma,
        }
    }
}

impl Font {
    /// A music font by name, any case; the default for nothing.
    pub fn music(name: Option<&str>) -> Option<Font> {
        match name.filter(|n| !n.is_empty()) {
            None => Some(Font::from(MusicFont::default())),
            Some(name) => MusicFont::find(name).map(Font::from),
        }
    }

    /// The font of a line of text. The sans and the mono face have no italic
    /// font: their letters are slanted ([`Font::slant`]).
    pub fn text(face: TextFace, bold: bool, italic: bool) -> Font {
        match (face, bold, italic) {
            (TextFace::Sans, false, _) => Font::Sans,
            (TextFace::Sans, true, _) => Font::SansBold,
            (TextFace::Mono, false, _) => Font::Mono,
            (TextFace::Mono, true, _) => Font::MonoBold,
            (TextFace::Serif, false, false) => Font::Serif,
            (TextFace::Serif, true, false) => Font::SerifBold,
            (TextFace::Serif, false, true) => Font::SerifItalic,
            (TextFace::Serif, true, true) => Font::SerifBoldItalic,
        }
    }

    /// The fonts that a character is looked for in, the font itself first:
    /// the sans font of the same weight, then the mono one (it has symbols
    /// that the sans font has not), then the kana.
    fn chain(self) -> impl Iterator<Item = Font> {
        let (sans, mono) = match self {
            Font::SansBold | Font::MonoBold | Font::SerifBold | Font::SerifBoldItalic => (Font::SansBold, Font::MonoBold),
            _ => (Font::Sans, Font::Mono),
        };
        [self, sans, mono, Font::Kana].into_iter()
    }

    fn find(self, c: char) -> Option<(Font, GlyphId)> {
        self.chain().find_map(|font| font.face().glyph_index(c).map(|glyph| (font, glyph)))
    }

    /// The glyph of a character and the font that has it. A character that
    /// no font has gets [`NO_GLYPH`], as wide as a kana or as a letter, and
    /// one with no width (a joiner, a combining mark) gets nothing.
    pub fn glyph(self, c: char) -> Option<(Font, GlyphId)> {
        self.find(c).or(match width(c) {
            ..=0 => None,
            1 => Some((Font::Sans, NO_GLYPH)),
            _ => Some((Font::Kana, NO_GLYPH)),
        })
    }

    /// The characters of a text that no font has, each one once: a drawing
    /// has empty boxes in their places.
    pub fn missing(self, text: &str) -> String {
        let mut out = String::new();
        for c in text.chars() {
            if width(c) > 0 && self.find(c).is_none() && !out.contains(c) {
                out.push(c);
            }
        }
        out
    }

    /// How far italic text of the font leans, in ems for each em of height:
    /// nothing for a font whose letters lean already.
    pub(crate) fn slant(self, italic: bool) -> f32 {
        if italic && matches!(self, Font::Sans | Font::SansBold | Font::Mono | Font::MonoBold) { 0.2 } else { 0.0 }
    }

    pub fn face(self) -> &'static Face<'static> {
        static FACES: OnceLock<Vec<Face<'static>>> = OnceLock::new();
        let faces = FACES.get_or_init(|| {
            DATA.iter()
                .map(|data| Face::parse(data, 0).expect("a font built into the program"))
                .collect()
        });
        &faces[self as usize]
    }

    /// The outline of a glyph in units of the font's em, y down, from a
    /// cache: a clef drawn a thousand times is read from the font once.
    pub fn outline(self, glyph: GlyphId) -> Option<Arc<Path>> {
        static CACHE: OnceLock<Mutex<Outlines>> = OnceLock::new();
        let cache = CACHE.get_or_init(Default::default);
        if let Some(found) = cache.lock().expect("a thread panicked while it held the lock").get(&(self, glyph.0)) {
            return found.clone();
        }
        let path = if glyph == NO_GLYPH { empty_box(self.advance(glyph)) } else { self.drawn(glyph) }.map(Arc::new);
        cache.lock().expect("a thread panicked while it held the lock").insert((self, glyph.0), path.clone());
        path
    }

    /// The outline of a glyph as the font has it.
    fn drawn(self, glyph: GlyphId) -> Option<Path> {
        let face = self.face();
        let mut builder = Outline {
            path: PathBuilder::new(),
            scale: 1.0 / f32::from(face.units_per_em()),
        };
        face.outline_glyph(glyph, &mut builder)?;
        builder.path.finish()
    }

    /// How far a glyph moves the pen, in ems.
    pub fn advance(self, glyph: GlyphId) -> f32 {
        let face = self.face();
        f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)) / f32::from(face.units_per_em())
    }

    /// The height above the baseline the font is laid out with, in ems.
    pub fn ascent(self) -> f32 {
        let face = self.face();
        f32::from(face.ascender()) / f32::from(face.units_per_em())
    }

    /// The height of a line, in ems.
    pub fn line_height(self) -> f32 {
        let face = self.face();
        (f32::from(face.ascender()) - f32::from(face.descender()) + f32::from(face.line_gap()))
            / f32::from(face.units_per_em())
    }
}

/// The glyph of a character that no font has. The fonts have a mark of their
/// own there (Inter a black one with words), so [`empty_box`] is drawn.
const NO_GLYPH: GlyphId = GlyphId(0);

/// The columns of a character in a terminal: 0, 1 or 2.
fn width(c: char) -> i32 {
    paw_scene::cells::text_width(c.encode_utf8(&mut [0; 4]))
}

/// A box of thin lines on the baseline, as high as a capital, in a place that
/// is `advance` wide, in ems.
fn empty_box(advance: f32) -> Option<Path> {
    const SIDE: f32 = 0.07;
    const LINE: f32 = 0.035;
    const HEIGHT: f32 = 0.72;
    let (left, right) = (SIDE, advance - SIDE);
    let mut path = PathBuilder::new();
    path.push_rect(Rect::from_ltrb(left, -HEIGHT, right, 0.0)?);
    // The hole goes the other way round, so that a fill leaves it open.
    path.move_to(left + LINE, -HEIGHT + LINE);
    path.line_to(left + LINE, -LINE);
    path.line_to(right - LINE, -LINE);
    path.line_to(right - LINE, -HEIGHT + LINE);
    path.close();
    path.finish()
}

struct Outline {
    path: PathBuilder,
    scale: f32,
}

// Font units go up; pixels go down.
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(x * self.scale, -y * self.scale);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(x * self.scale, -y * self.scale);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let s = self.scale;
        self.path.quad_to(x1 * s, -y1 * s, x * s, -y * s);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let s = self.scale;
        self.path.cubic_to(x1 * s, -y1 * s, x2 * s, -y2 * s, x * s, -y * s);
    }
    fn close(&mut self) {
        self.path.close();
    }
}

/// A music font's SMuFL metadata: `fontName`, `fontVersion`,
/// `engravingDefaults` (thicknesses and the like, in staff spaces),
/// `glyphBBoxes` and `glyphsWithAnchors` (by glyph name, in staff spaces,
/// y up), and `glyphs`, every SMuFL glyph name with its code point.
pub fn smufl(name: Option<&str>) -> Option<Value> {
    static PARSED: OnceLock<Vec<Value>> = OnceLock::new();
    let font = Font::music(name)?;
    let parsed = PARSED.get_or_init(|| {
        let names: Value =
            serde_json::from_str(include_str!("../fonts/glyphnames.json")).unwrap_or_default();
        METADATA
            .iter()
            .map(|text| {
                let mut value: Value = serde_json::from_str(text).unwrap_or_default();
                value["glyphs"] = names.clone();
                value
            })
            .collect()
    });
    parsed.get(font as usize).cloned()
}

/// A music font's glyph as path commands, `["M", x, y, "C", ...]`, in staff
/// spaces from its origin, y down: for a frontend that cannot draw the font
/// and is given each glyph as a path. Nothing for a glyph it has not.
pub fn glyph_outline(name: Option<&str>, codepoint: u32) -> Option<Vec<Value>> {
    let font = Font::music(name)?;
    let glyph = font.face().glyph_index(char::from_u32(codepoint)?)?;
    let path = font.outline(glyph)?;
    // An em is four staff spaces; a thousandth of a space is fine enough.
    let n = |v: f32| Value::from((f64::from(v) * 4000.0).round() / 1000.0);
    let mut out = Vec::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => out.extend(["M".into(), n(p.x), n(p.y)]),
            PathSegment::LineTo(p) => out.extend(["L".into(), n(p.x), n(p.y)]),
            PathSegment::QuadTo(a, p) => out.extend(["Q".into(), n(a.x), n(a.y), n(p.x), n(p.y)]),
            PathSegment::CubicTo(a, b, p) => {
                out.extend(["C".into(), n(a.x), n(a.y), n(b.x), n(b.y), n(p.x), n(p.y)])
            }
            PathSegment::Close => out.push("Z".into()),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_font_built_in_parses_and_draws_its_glyphs() {
        for font in [
            Font::Leland,
            Font::Bravura,
            Font::Petaluma,
            Font::Sans,
            Font::SansBold,
            Font::Mono,
            Font::MonoBold,
            Font::Serif,
            Font::SerifBold,
            Font::SerifItalic,
            Font::SerifBoldItalic,
        ] {
            let face = font.face();
            let probe = if (font as usize) < 3 { '\u{E050}' } else { 'A' };
            let glyph = face.glyph_index(probe).expect("the font has its glyph");
            let path = font.outline(glyph).expect("an outline");
            assert!(path.bounds().width() > 0.1, "{font:?}");
        }
    }

    #[test]
    fn a_treble_clef_sits_on_its_line_as_the_metadata_says() {
        // The G clef's origin is on the G line; its box reaches about four
        // staff spaces up and two and a half down (an em is four spaces).
        let meta = smufl(None).unwrap();
        let bbox = &meta["glyphBBoxes"]["gClef"];
        let (ne, sw) = (bbox["bBoxNE"][1].as_f64().unwrap(), bbox["bBoxSW"][1].as_f64().unwrap());
        assert_eq!(meta["glyphs"]["gClef"], 0xE050);
        let font = Font::Leland;
        let path = font.outline(font.face().glyph_index('\u{E050}').unwrap()).unwrap();
        let b = path.bounds();
        assert!((f64::from(-b.top() * 4.0) - ne).abs() < 0.05, "{} against {ne}", -b.top() * 4.0);
        assert!((f64::from(-b.bottom() * 4.0) - sw).abs() < 0.05);
        assert!(meta["engravingDefaults"]["staffLineThickness"].as_f64().unwrap() > 0.05);
        assert!(smufl(Some("bravura")).is_some() && smufl(Some("petaluma")).is_some());
        assert!(smufl(Some("Comic Sans")).is_none());
    }

    #[test]
    fn a_character_comes_from_the_first_font_that_has_it() {
        for (c, font) in [('A', Font::SerifBold), ('▸', Font::MonoBold), ('さ', Font::Kana), ('ー', Font::Kana)] {
            let (found, glyph) = Font::SerifBold.glyph(c).expect("a glyph");
            assert_eq!(found, font, "{c}");
            assert!(font.outline(glyph).is_some(), "{c} is drawn");
        }
        assert!(Font::Serif.glyph('\u{200d}').is_none(), "a joiner has no box");
        assert_eq!(Font::Serif.missing("さくら 桜, 桜 한 é\u{301}"), "桜한");
    }

    #[test]
    fn a_character_that_no_font_has_is_a_box_of_thin_lines_as_wide_as_the_character() {
        use tiny_skia::{FillRule, Paint, Pixmap, Transform};
        for (c, wide) in [('桜', 0.9..1.1), ('ب', 0.5..0.7)] {
            let (font, glyph) = Font::SerifBold.glyph(c).expect("a box");
            let advance = font.advance(glyph);
            assert!(wide.contains(&advance), "{c} is {advance} wide");
            let path = font.outline(glyph).expect("an outline");
            for rule in [FillRule::Winding, FillRule::EvenOdd] {
                let mut map = Pixmap::new(100, 100).unwrap();
                map.fill_path(&path, &Paint::default(), rule, Transform::from_row(100.0, 0.0, 0.0, 100.0, 0.0, 100.0), None);
                let inked: f32 = map.pixels().iter().map(|p| f32::from(p.alpha()) / 255.0).sum();
                let part = inked / (path.bounds().width() * path.bounds().height() * 10_000.0);
                assert!((0.05..0.25).contains(&part), "{c}: {part} of the box is ink, by {rule:?}");
            }
        }
    }

    #[test]
    fn a_glyph_outline_is_given_in_staff_spaces() {
        // A black note head is about 1.3 spaces wide and a space high.
        let path = glyph_outline(None, 0xE0A4).unwrap();
        assert_eq!(path[0], "M");
        let numbers: Vec<f64> = path.iter().filter_map(Value::as_f64).collect();
        assert!(numbers.iter().all(|v| v.abs() < 1.5), "{numbers:?}");
        assert!(numbers.iter().cloned().fold(0.0, f64::max) > 1.2);
        assert!(glyph_outline(Some("Comic Sans"), 0xE0A4).is_none());
    }
}
