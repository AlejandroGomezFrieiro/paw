//! The operations of a drawing (what `paw.canvas.paint` returns), one type
//! for the kernel that takes them from a view and for each frontend that
//! paints them. On the wire each operation is a list: its letter, then its
//! values in a fixed order. Positions and sizes are in pixels of the
//! drawing.
//!
//! ```text
//! { "r", x, y, w, h, fill, stroke, stroke width, radius }
//! { "t", x, y, text, colour, size, bold (0 or 1), align, width, face, italic (0 or 1) }
//! { "p", path commands, stroke, stroke width, fill }
//! { "m", x, y, w, h, text, colour, background, attributes }
//! { "g", x, y, size, code point, colour, font }
//! { "i", x, y, w, h, key, sx, sy, sw, sh }
//! { "cut", x, top, bottom }
//! { "layer", name }
//! ```
//!
//! A colour is `#rrggbb` or `#rrggbbaa`, and an empty text or nil is no
//! colour. A value that a list leaves out, or gives as nil, takes its
//! default. A value of the wrong type is an error that names the operation
//! and the value: the kernel refuses the drawing where a view gives it.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::color::Rgba;

/// The colour of text with no colour of its own.
pub const WHITE: Rgba = Rgba::rgb(255, 255, 255);

/// One operation of a drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum PaintOp {
    /// A rectangle, filled, stroked or both, with round corners of `radius`.
    Rect { x: f32, y: f32, w: f32, h: f32, fill: Option<Rgba>, stroke: Option<Rgba>, width: f32, radius: f32 },
    /// A line of text in the font of its `face`, its top at `y`, aligned on
    /// `x`, cut at `width` pixels when it has one.
    Text {
        x: f32,
        y: f32,
        text: String,
        colour: Rgba,
        size: f32,
        bold: bool,
        align: Align,
        width: Option<f32>,
        face: TextFace,
        italic: bool,
    },
    /// A path in the commands of SVG (`M`, `L`, `C`, `Q`, `Z`, absolute).
    Path { commands: String, stroke: Option<Rgba>, width: f32, fill: Option<Rgba> },
    /// Text in the mono font over the box of cells `x, y, w, h`, with the
    /// attributes of a cell (1 bold, 8 underline, 32 strike).
    Mono { x: f32, y: f32, w: f32, h: f32, text: String, colour: Rgba, background: Option<Rgba>, attrs: u32 },
    /// A glyph of a SMuFL music font with its origin at `x, y`, `size`
    /// pixels to the em.
    Glyph { x: f32, y: f32, size: f32, codepoint: char, colour: Rgba, font: MusicFont },
    /// The part `src` (fractions of its width and height: x, y, w, h) of
    /// the picture of pixels kept under `key`, over the rectangle `x, y, w, h`.
    Image { x: f32, y: f32, w: f32, h: f32, key: String, src: [f32; 4] },
    /// Where the drawing may be cut into pieces, between `top` and `bottom`
    /// (the whole height without them). It draws nothing.
    Cut { x: f32, top: Option<f32>, bottom: Option<f32> },
    /// The operations after it, up to the next layer, are of the layer
    /// `name`. The page is the layer `base`, and the layer of no name.
    Layer { name: Option<String> },
}

/// Where a line of text stands from its `x`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    fn word(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
        }
    }
}

/// The faces that a line of text can have, by name: the sans and the mono
/// face of the screen, and the serif face of printed music.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextFace {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl TextFace {
    pub const ALL: [TextFace; 3] = [TextFace::Sans, TextFace::Serif, TextFace::Mono];

    pub fn name(self) -> &'static str {
        match self {
            TextFace::Sans => "sans",
            TextFace::Serif => "serif",
            TextFace::Mono => "mono",
        }
    }

    /// The face of a name; the sans face for an empty one.
    pub fn find(name: &str) -> Option<TextFace> {
        if name.is_empty() {
            return Some(TextFace::default());
        }
        TextFace::ALL.into_iter().find(|face| face.name() == name)
    }
}

/// The SMuFL music fonts that paw has, by name in any case; Leland when the
/// operation names none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MusicFont {
    #[default]
    Leland,
    Bravura,
    Petaluma,
}

impl MusicFont {
    pub const ALL: [MusicFont; 3] = [MusicFont::Leland, MusicFont::Bravura, MusicFont::Petaluma];

    pub fn name(self) -> &'static str {
        match self {
            MusicFont::Leland => "Leland",
            MusicFont::Bravura => "Bravura",
            MusicFont::Petaluma => "Petaluma",
        }
    }

    pub fn find(name: &str) -> Option<MusicFont> {
        MusicFont::ALL.into_iter().find(|font| font.name().eq_ignore_ascii_case(name))
    }
}

impl PaintOp {
    /// The key of the picture of pixels that the operation shows.
    pub fn picture_key(&self) -> Option<&str> {
        match self {
            PaintOp::Image { key, .. } => Some(key),
            _ => None,
        }
    }

    /// The operation as the wire has it: its letter, then its values.
    pub fn to_list(&self) -> Value {
        let colour = |c: &Option<Rgba>| c.map_or_else(String::new, |c| c.to_string());
        let list: Vec<Value> = match self {
            PaintOp::Rect { x, y, w, h, fill, stroke, width, radius } => vec![
                "r".into(),
                num(*x),
                num(*y),
                num(*w),
                num(*h),
                colour(fill).into(),
                colour(stroke).into(),
                num(*width),
                num(*radius),
            ],
            PaintOp::Text { x, y, text, colour: c, size, bold, align, width, face, italic } => {
                let mut list = vec![
                    "t".into(),
                    num(*x),
                    num(*y),
                    text.as_str().into(),
                    c.to_string().into(),
                    num(*size),
                    u8::from(*bold).into(),
                    align.word().into(),
                    width.map_or(Value::Null, num),
                ];
                if *italic || *face != TextFace::default() {
                    list.extend([face.name().into(), u8::from(*italic).into()]);
                }
                list
            }
            PaintOp::Path { commands, stroke, width, fill } => {
                vec!["p".into(), commands.as_str().into(), colour(stroke).into(), num(*width), colour(fill).into()]
            }
            PaintOp::Mono { x, y, w, h, text, colour: c, background, attrs } => vec![
                "m".into(),
                num(*x),
                num(*y),
                num(*w),
                num(*h),
                text.as_str().into(),
                c.to_string().into(),
                colour(background).into(),
                (*attrs).into(),
            ],
            PaintOp::Glyph { x, y, size, codepoint, colour: c, font } => vec![
                "g".into(),
                num(*x),
                num(*y),
                num(*size),
                u32::from(*codepoint).into(),
                c.to_string().into(),
                font.name().into(),
            ],
            PaintOp::Image { x, y, w, h, key, src } => {
                let mut list = vec!["i".into(), num(*x), num(*y), num(*w), num(*h), key.as_str().into()];
                list.extend(src.iter().map(|v| num(*v)));
                list
            }
            PaintOp::Cut { x, top, bottom } => {
                vec!["cut".into(), num(*x), top.map_or(Value::Null, num), bottom.map_or(Value::Null, num)]
            }
            PaintOp::Layer { name } => vec!["layer".into(), name.as_deref().map_or(Value::Null, Value::from)],
        };
        Value::Array(list)
    }

    /// An operation from the list that the wire has.
    ///
    /// # Errors
    ///
    /// The list has no known letter first, or a value of the wrong type.
    pub fn from_list(list: &[Value]) -> Result<PaintOp, PaintOpError> {
        let letter = list.first().and_then(Value::as_str).unwrap_or_default();
        let at = Values { letter, list };
        Ok(match letter {
            "r" => PaintOp::Rect {
                x: at.number(1, "x")?,
                y: at.number(2, "y")?,
                w: at.number(3, "w")?,
                h: at.number(4, "h")?,
                fill: at.colour(5, "fill")?,
                stroke: at.colour(6, "stroke")?,
                width: at.number_or(7, "stroke width", 1.0)?,
                radius: at.number_or(8, "radius", 0.0)?,
            },
            "t" => PaintOp::Text {
                x: at.number(1, "x")?,
                y: at.number(2, "y")?,
                text: at.text(3, "text")?,
                colour: at.colour(4, "colour")?.unwrap_or(WHITE),
                size: at.number_or(5, "size", 12.0)?,
                bold: at.number_or(6, "bold", 0.0)? > 0.5,
                align: at.align(7)?,
                width: at.maybe_number(8, "width")?,
                face: at.face(9)?,
                italic: at.number_or(10, "italic", 0.0)? > 0.5,
            },
            "p" => PaintOp::Path {
                commands: at.text(1, "path")?,
                stroke: at.colour(2, "stroke")?,
                width: at.number_or(3, "stroke width", 1.0)?,
                fill: at.colour(4, "fill")?,
            },
            "m" => PaintOp::Mono {
                x: at.number(1, "x")?,
                y: at.number(2, "y")?,
                w: at.number(3, "w")?,
                h: at.number(4, "h")?,
                text: at.text(5, "text")?,
                colour: at.colour(6, "colour")?.unwrap_or(WHITE),
                background: at.colour(7, "background")?,
                attrs: at.attrs(8)?,
            },
            "g" => PaintOp::Glyph {
                x: at.number(1, "x")?,
                y: at.number(2, "y")?,
                size: at.number(3, "size")?,
                codepoint: at.codepoint(4)?,
                colour: at.colour(5, "colour")?.unwrap_or(WHITE),
                font: at.font(6)?,
            },
            "i" => PaintOp::Image {
                x: at.number(1, "x")?,
                y: at.number(2, "y")?,
                w: at.number(3, "w")?,
                h: at.number(4, "h")?,
                key: at.text(5, "key")?,
                src: [
                    at.number_or(6, "sx", 0.0)?,
                    at.number_or(7, "sy", 0.0)?,
                    at.number_or(8, "sw", 1.0)?,
                    at.number_or(9, "sh", 1.0)?,
                ],
            },
            "cut" => PaintOp::Cut { x: at.number(1, "x")?, top: at.maybe_number(2, "top")?, bottom: at.maybe_number(3, "bottom")? },
            "layer" => PaintOp::Layer { name: at.maybe_text(1, "name")? },
            _ => return Err(PaintOpError(format!("a paint operation starts with r, t, p, m, g, i, cut or layer, not {}", shown(list.first())))),
        })
    }
}

/// Whole numbers go on the wire without a decimal point.
fn num(v: f32) -> Value {
    crate::number(f64::from(v))
}

/// An operation of a drawing that is not understood.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PaintOpError(String);

/// The values of one list, read by place.
struct Values<'a> {
    letter: &'a str,
    list: &'a [Value],
}

impl Values<'_> {
    fn get(&self, at: usize) -> Option<&Value> {
        self.list.get(at).filter(|v| !v.is_null())
    }

    fn wrong(&self, name: &str, wants: &str, at: usize) -> PaintOpError {
        PaintOpError(format!("the paint operation `{}` needs {wants} for {name}, not {}", self.letter, shown(self.list.get(at))))
    }

    fn maybe_number(&self, at: usize, name: &str) -> Result<Option<f32>, PaintOpError> {
        match self.get(at) {
            None => Ok(None),
            Some(v) => v.as_f64().map(|v| Some(crate::units_of(v))).ok_or_else(|| self.wrong(name, "a number", at)),
        }
    }

    fn number(&self, at: usize, name: &str) -> Result<f32, PaintOpError> {
        self.maybe_number(at, name)?.ok_or_else(|| self.wrong(name, "a number", at))
    }

    fn number_or(&self, at: usize, name: &str, or: f32) -> Result<f32, PaintOpError> {
        Ok(self.maybe_number(at, name)?.unwrap_or(or))
    }

    fn maybe_text(&self, at: usize, name: &str) -> Result<Option<String>, PaintOpError> {
        match self.get(at) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(Value::Number(n)) => Ok(Some(n.to_string())),
            Some(_) => Err(self.wrong(name, "a text", at)),
        }
    }

    fn text(&self, at: usize, name: &str) -> Result<String, PaintOpError> {
        Ok(self.maybe_text(at, name)?.unwrap_or_default())
    }

    fn colour(&self, at: usize, name: &str) -> Result<Option<Rgba>, PaintOpError> {
        match self.get(at) {
            None => Ok(None),
            Some(Value::String(s)) if s.is_empty() => Ok(None),
            Some(Value::String(s)) if s.starts_with('#') => s.parse().map(Some).map_err(|_| self.wrong(name, "#rrggbb or #rrggbbaa", at)),
            Some(_) => Err(self.wrong(name, "#rrggbb or #rrggbbaa", at)),
        }
    }

    fn align(&self, at: usize) -> Result<Align, PaintOpError> {
        match self.get(at).map(|v| v.as_str()) {
            None | Some(Some("left")) => Ok(Align::Left),
            Some(Some("center")) => Ok(Align::Center),
            Some(Some("right")) => Ok(Align::Right),
            Some(_) => Err(self.wrong("align", "left, center or right", at)),
        }
    }

    fn face(&self, at: usize) -> Result<TextFace, PaintOpError> {
        let name = self.maybe_text(at, "face")?.unwrap_or_default();
        TextFace::find(&name).ok_or_else(|| self.wrong("face", "sans, serif or mono", at))
    }

    fn attrs(&self, at: usize) -> Result<u32, PaintOpError> {
        match self.get(at) {
            None => Ok(0),
            Some(v) => v.as_u64().and_then(|v| u32::try_from(v).ok()).ok_or_else(|| self.wrong("attributes", "a whole number", at)),
        }
    }

    fn codepoint(&self, at: usize) -> Result<char, PaintOpError> {
        let found = match self.get(at) {
            Some(Value::Number(n)) => n.as_u64().and_then(|c| u32::try_from(c).ok()).and_then(char::from_u32),
            Some(Value::String(s)) => s.chars().next(),
            _ => None,
        };
        found.ok_or_else(|| self.wrong("code point", "a character or its number", at))
    }

    fn font(&self, at: usize) -> Result<MusicFont, PaintOpError> {
        match self.maybe_text(at, "font")?.filter(|name| !name.is_empty()) {
            None => Ok(MusicFont::Leland),
            Some(name) => MusicFont::find(&name).ok_or_else(|| self.wrong("font", "Leland, Bravura or Petaluma", at)),
        }
    }
}

fn shown(value: Option<&Value>) -> String {
    value.map_or_else(|| "nothing".into(), Value::to_string)
}

impl Serialize for PaintOp {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_list().serialize(s)
    }
}

impl<'de> Deserialize<'de> for PaintOp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<PaintOp, D::Error> {
        let list = Vec::<Value>::deserialize(d)?;
        PaintOp::from_list(&list).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_operation_comes_back_the_same_from_its_list() {
        let ops = json!([
            ["r", 1, 2, 3, 4, "#ff0000", "#00ff0080", 2, 1.5],
            ["t", 1, 2, "Bass", "#102030", 14, 1, "center", 80],
            ["t", 1, 2, "dolce", "#102030", 14, 0, "left", null, "serif", 1],
            ["t", 1, 2, "dolce", "#102030", 14, 0, "left", null, "mono", 1],
            ["p", "M 0 0 L 4 4", "#ffffff", 1, ""],
            ["m", 0, 0, 8, 16, "ab", "#ffffff", "#000000", 9],
            ["g", 3, 4, 20, 57412, "#ffffff", "Bravura"],
            ["i", 0, 0, 10, 10, "px:1", 0, 0, 0.5, 1],
            ["cut", 12, null, 40],
            ["layer", "cursor"]
        ]);
        let parsed: Vec<PaintOp> = serde_json::from_value(ops.clone()).expect("the operations");
        assert_eq!(serde_json::to_value(&parsed).expect("the lists"), ops);
    }

    #[test]
    fn a_value_left_out_takes_its_default() {
        let parsed: Vec<PaintOp> = serde_json::from_value(json!([["r", 0, 0, 1, 1], ["t", 0, 0, "a"], ["g", 0, 0, 20, "x"]])).expect("the operations");
        assert_eq!(
            parsed,
            [
                PaintOp::Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0, fill: None, stroke: None, width: 1.0, radius: 0.0 },
                PaintOp::Text { x: 0.0, y: 0.0, text: "a".into(), colour: WHITE, size: 12.0, bold: false, align: Align::Left, width: None, face: TextFace::Sans, italic: false },
                PaintOp::Glyph { x: 0.0, y: 0.0, size: 20.0, codepoint: 'x', colour: WHITE, font: MusicFont::Leland },
            ]
        );
    }

    #[test]
    fn a_wrong_value_names_the_operation_and_the_value() {
        let cases = [
            (json!(["r", "a", 0, 1, 1]), "the paint operation `r` needs a number for x, not \"a\""),
            (json!(["t", 0, 0, "a", "", 12, 0, "left", "wide"]), "the paint operation `t` needs a number for width, not \"wide\""),
            (json!(["t", 0, 0, "a", "red"]), "the paint operation `t` needs #rrggbb or #rrggbbaa for colour, not \"red\""),
            (json!(["t", 0, 0, "a", "", 12, 0, "middle"]), "the paint operation `t` needs left, center or right for align, not \"middle\""),
            (json!(["t", 0, 0, "a", "", 12, 0, "left", 80, "Times"]), "the paint operation `t` needs sans, serif or mono for face, not \"Times\""),
            (json!(["g", 0, 0, 20, 65, "", "Times"]), "the paint operation `g` needs Leland, Bravura or Petaluma for font, not \"Times\""),
            (json!(["q", 0]), "a paint operation starts with r, t, p, m, g, i, cut or layer, not \"q\""),
        ];
        for (list, message) in cases {
            let error = serde_json::from_value::<PaintOp>(list.clone()).expect_err("a wrong operation");
            assert_eq!(error.to_string(), message, "{list}");
        }
    }
}
