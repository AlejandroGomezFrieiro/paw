//! The shades of the color of a part (`paw.draw.hue`): the kernel makes
//! their highlight groups the first time that a frame draws with a color,
//! so that the painter draws the first frame of a project too.
//!
//! The kernel is the one owner of the rule of the shades. Lua gives it the
//! colors of the palette and how the terminal shows them
//! ([`HuePalette`]), and asks it for the groups of a color
//! (`paw.api.hue_make`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use schemars::JsonSchema;
use serde::Deserialize;

use crate::grid::{BOLD, Color, Highlight, Highlights, ITALIC, Style};

/// A color as `#rrggbb`, by its channels.
pub(crate) type Rgb = (u8, u8, u8);

/// A color that the terminal is shown in place of a color of the palette:
/// one of its 256 colors, or its own (`default`).
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum Shown {
    Index(u8),
    Named(String),
}

/// What the shades read besides the color: the colors of the palette, and
/// how the terminal shows a color.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub(crate) struct HuePalette {
    /// The background of the screen (`#rrggbb`).
    bg: String,
    /// The text that is dimmed.
    dim: String,
    /// The lines that are lit.
    line_hi: String,
    /// The terminal shows 24-bit color: else each `#rrggbb` shows as the
    /// nearest of the 256 colors.
    truecolor: bool,
    /// The colors of the palette that the terminal shows as its own, as a
    /// foreground and as a background (`paw.opt.termpalette`).
    #[serde(default)]
    shown_fg: HashMap<String, Shown>,
    #[serde(default)]
    shown_bg: HashMap<String, Shown>,
    /// The colors of a meter: unlit, low, middle and high.
    meter: [String; 4],
    /// The colors that the parts with no color of their own take in turn,
    /// by their place in the part list (`paw.theme.hues`).
    #[serde(default)]
    hues: Vec<String>,
}

/// The shades of each color that the kernel made, and the palette that
/// it made them with.
#[derive(Default)]
pub(crate) struct Hues {
    palette: Option<HuePalette>,
    made: BTreeSet<Rgb>,
}

/// How many colors get groups at most: a script can name any color.
const MADE_MAX: usize = 4096;

/// The names of the shades, in the order of [`shades`].
const NAMES: [&str; 13] =
    ["fg", "title", "body", "title_cur", "body_cur", "title_off", "body_off", "lane_sel", "note", "note_soft", "note_faint", "pill", "plate"];

/// One shade: its 24-bit colors and its attributes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shade {
    fg: Rgb,
    bg: Option<Rgb>,
    on: u8,
}

impl Hues {
    /// The colors that the parts take in turn and the color of the master,
    /// from the palette. None before Lua gives the palette.
    pub(crate) fn theme(&self) -> Option<(&[String], &str)> {
        self.palette.as_ref().map(|palette| (&palette.hues[..], palette.dim.as_str()))
    }

    /// Take a new palette, and make the shades of each color made before
    /// again with it. True when a group changed.
    pub(crate) fn set_palette(&mut self, palette: HuePalette, highlights: &mut Highlights) -> bool {
        define_meters(&palette, highlights);
        self.palette = Some(palette);
        let made: Vec<Rgb> = self.made.iter().copied().collect();
        for colour in &made {
            self.define(*colour, highlights);
        }
        !made.is_empty()
    }

    /// Make the groups of the shades of `colour` (`#rrggbb`) when they are
    /// not made yet. False when the kernel has no palette yet, `colour`
    /// is not a color, or [`MADE_MAX`] colors have groups already.
    pub(crate) fn make(&mut self, colour: &str, highlights: &mut Highlights) -> bool {
        let Some(rgb) = parse(colour) else { return false };
        if self.made.contains(&rgb) {
            return true;
        }
        if self.palette.is_none() || self.made.len() >= MADE_MAX {
            return false;
        }
        self.define(rgb, highlights);
        self.made.insert(rgb);
        true
    }

    fn define(&self, colour: Rgb, highlights: &mut Highlights) {
        let Some(palette) = &self.palette else { return };
        for (name, shade) in NAMES.iter().zip(shades(colour, palette)) {
            let group = group(name, colour);
            let full = Style { fg: Some(rgb_colour(shade.fg)), bg: shade.bg.map(rgb_colour), on: shade.on, off: 0 };
            let shown = Style { fg: Some(palette.shown(shade.fg, &palette.shown_fg)), bg: shade.bg.map(|bg| palette.shown(bg, &palette.shown_bg)), ..full };
            highlights.set(&group, Highlight::Style(shown));
            if shown != full {
                highlights.set_full(&group, Highlight::Style(full));
            }
        }
    }
}

/// The highlight groups of the shades of `colour` (`#rrggbb`), by the
/// name of each shade: `Hue_<shade>_<rrggbb>`. None when `colour` is not
/// a color.
pub(crate) fn groups(colour: &str) -> Option<BTreeMap<String, String>> {
    let rgb = parse(colour)?;
    Some(NAMES.iter().map(|name| ((*name).to_string(), group(name, rgb))).collect())
}

/// The highlight group of the shade `name` of `colour`.
fn group(name: &str, colour: Rgb) -> String {
    let (r, g, b) = colour;
    format!("Hue_{name}_{r:02x}{g:02x}{b:02x}")
}

/// The names of the levels of a meter in the groups of a meter of two
/// sides, in the order of [`HuePalette::meter`].
const LEVELS: [&str; 4] = ["off", "MeterLow", "MeterMid", "MeterHigh"];

/// Make the groups of the cells of a meter of two sides: one for each
/// level of the upper half (the left side) and of the lower half
/// (`crate::painter::stereo_group`).
fn define_meters(palette: &HuePalette, highlights: &mut Highlights) {
    let colours: Vec<Rgb> = palette.meter.iter().map(|colour| parse(colour).unwrap_or((0, 0, 0))).collect();
    for (up, fg) in LEVELS.iter().zip(&colours) {
        for (down, bg) in LEVELS.iter().zip(&colours) {
            let full = Style { fg: Some(rgb_colour(*fg)), bg: Some(rgb_colour(*bg)), on: 0, off: 0 };
            let shown = Style { fg: Some(palette.shown(*fg, &palette.shown_fg)), bg: Some(palette.shown(*bg, &palette.shown_bg)), ..full };
            let group = super::stereo_group(up, down);
            highlights.set(&group, Highlight::Style(shown));
            if shown != full {
                highlights.set_full(&group, Highlight::Style(full));
            }
        }
    }
}

impl HuePalette {
    /// The color that the terminal is shown for `colour`: its own form of
    /// a color of the palette, else the color, or its nearest of the 256.
    fn shown(&self, colour: Rgb, own: &HashMap<String, Shown>) -> Color {
        match own.get(&hex(colour)) {
            Some(Shown::Index(index)) => Color::Indexed(*index),
            Some(Shown::Named(name)) => Color::parse(name).unwrap_or_default(),
            None if self.truecolor => rgb_colour(colour),
            None => Color::Indexed(nearest256(colour)),
        }
    }
}

/// The shades of `colour` with `palette`, in the order of [`NAMES`], as
/// `paw.draw.hue` gives them.
fn shades(colour: Rgb, palette: &HuePalette) -> [Shade; 13] {
    let bg = parse(&palette.bg).unwrap_or((0, 0, 0));
    let dim = parse(&palette.dim).unwrap_or(bg);
    let line_hi = parse(&palette.line_hi).unwrap_or(bg);
    let dark = mix(colour, (0, 0, 0), 0.78);
    let ink = if is_dark(bg) { (255, 255, 255) } else { (0, 0, 0) };
    let shade = |fg, bg, on| Shade { fg, bg, on };
    [
        shade(colour, None, 0),
        shade(mix(colour, ink, 0.85), Some(mix(bg, colour, 0.55)), BOLD),
        shade(mix(bg, colour, 0.75), Some(mix(bg, colour, 0.20)), 0),
        shade(dark, Some(colour), BOLD),
        shade(mix(colour, ink, 0.25), Some(mix(bg, colour, 0.34)), 0),
        shade(dim, Some(mix(bg, colour, 0.10)), ITALIC),
        shade(mix(bg, colour, 0.30), Some(mix(bg, colour, 0.06)), 0),
        shade(line_hi, Some(mix(bg, colour, 0.06)), 0),
        shade(dark, Some(colour), 0),
        shade(dark, Some(mix(bg, colour, 0.82)), 0),
        shade(dark, Some(mix(bg, colour, 0.6)), 0),
        shade(dark, Some(colour), BOLD),
        shade(mix(colour, ink, 0.85), Some(mix(bg, colour, 0.55)), BOLD),
    ]
}

/// The channels of `#rrggbb`.
pub(crate) fn parse(text: &str) -> Option<Rgb> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let pair = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some((pair(0)?, pair(2)?, pair(4)?))
}

fn hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn rgb_colour((r, g, b): Rgb) -> Color {
    Color::Rgb(r, g, b)
}

/// The color `t` of the way from `a` to `b`.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "each channel is clamped to 0..=255 first")]
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let channel = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t + 0.5).floor().clamp(0.0, 255.0) as u8;
    (channel(a.0, b.0), channel(a.1, b.1), channel(a.2, b.2))
}

/// Whether light text reads on `colour`.
fn is_dark((r, g, b): Rgb) -> bool {
    0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b) < 128.0
}

/// The levels of the 6x6x6 cube of the 256 colors.
const CUBE: [i32; 6] = [0, 95, 135, 175, 215, 255];

/// The index of the level of the cube nearest to `v`, the first of two.
fn nearest_level(v: i32) -> usize {
    (0..CUBE.len()).min_by_key(|&i| (CUBE[i] - v).abs()).unwrap_or(0)
}

/// The nearest of the 256 colors to `colour`, from the cube (16 to 231)
/// or the grays (232 to 255), as `paw.draw.nearest256` gives it. A color
/// with little hue gets a gray.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the gray is clamped to 0..=23 and the levels are under 6")]
fn nearest256((r, g, b): Rgb) -> u8 {
    let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
    let (mut ri, mut gi, mut bi) = (nearest_level(r), nearest_level(g), nearest_level(b));
    let spread = r.max(g).max(b) - r.min(g).min(b);
    let grey_point = |ri: usize, gi: usize, bi: usize| ri == gi && gi == bi;
    if spread > 28 && grey_point(ri, gi, bi) {
        let around = |v: i32| {
            let low = CUBE.iter().rposition(|&level| level <= v).unwrap_or(0);
            [low, (low + 1).min(5)]
        };
        let mut best: Option<(i32, usize, usize, usize)> = None;
        for a in around(r) {
            for b2 in around(g) {
                for c3 in around(b) {
                    if grey_point(a, b2, c3) {
                        continue;
                    }
                    let d = (CUBE[a] - r).pow(2) + (CUBE[b2] - g).pow(2) + (CUBE[c3] - b).pow(2);
                    if best.is_none_or(|(least, ..)| d < least) {
                        best = Some((d, a, b2, c3));
                    }
                }
            }
        }
        if let Some((_, a, b2, c3)) = best {
            (ri, gi, bi) = (a, b2, c3);
        }
    }
    let dist = (CUBE[ri] - r).pow(2) + (CUBE[gi] - g).pow(2) + (CUBE[bi] - b).pow(2);
    let grey = ((f64::from(r + g + b) / 3.0 - 8.0) / 10.0 + 0.5).floor().clamp(0.0, 23.0) as i32;
    let level = 8 + grey * 10;
    let grey_dist = (level - r).pow(2) + (level - g).pow(2) + (level - b).pow(2);
    if spread <= 28 || (grey_dist < dist && grey_point(ri, gi, bi)) {
        return 232 + grey as u8;
    }
    16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_of_the_256_colors_is_the_one_that_paw_draw_gives() {
        let cases = [
            ((0x6f, 0xbf, 0x73), 71),
            ((0x20, 0x24, 0x2d), 235),
            ((0xff, 0xff, 0xff), 255),
            ((0x80, 0x20, 0x20), 88),
            ((0x70, 0x60, 0x60), 241),
            ((0x90, 0x70, 0x60), 95),
            ((0x50, 0x5f, 0x70), 60),
        ];
        for (colour, index) in cases {
            assert_eq!(nearest256(colour), index, "the nearest of {}", hex(colour));
        }
    }

    fn palette(bg: &str) -> HuePalette {
        HuePalette {
            bg: bg.into(),
            dim: "#808080".into(),
            line_hi: "#909090".into(),
            truecolor: true,
            shown_fg: HashMap::new(),
            shown_bg: HashMap::new(),
            meter: ["#202020".into(), "#00ff00".into(), "#ffff00".into(), "#ff0000".into()],
            hues: Vec::new(),
        }
    }

    #[test]
    fn the_shades_of_a_color_on_a_dark_background_are_the_ones_that_paw_draw_hue_gave() {
        let shades: [(&str, Rgb, Option<Rgb>, u8); 13] = [
            ("fg", (0xe0, 0x60, 0x5a), None, 0),
            ("title", (0xfa, 0xe7, 0xe6), Some((0x89, 0x42, 0x46)), BOLD),
            ("body", (0xb0, 0x50, 0x4f), Some((0x45, 0x2b, 0x37)), 0),
            ("title_cur", (0x31, 0x15, 0x14), Some((0xe0, 0x60, 0x5a)), BOLD),
            ("body_cur", (0xe8, 0x88, 0x83), Some((0x60, 0x34, 0x3d)), 0),
            ("title_off", (0x80, 0x80, 0x80), Some((0x31, 0x25, 0x32)), ITALIC),
            ("body_off", (0x58, 0x32, 0x3b), Some((0x2a, 0x22, 0x31)), 0),
            ("lane_sel", (0x90, 0x90, 0x90), Some((0x2a, 0x22, 0x31)), 0),
            ("note", (0x31, 0x15, 0x14), Some((0xe0, 0x60, 0x5a)), 0),
            ("note_soft", (0x31, 0x15, 0x14), Some((0xbd, 0x54, 0x52)), 0),
            ("note_faint", (0x31, 0x15, 0x14), Some((0x92, 0x46, 0x48)), 0),
            ("pill", (0x31, 0x15, 0x14), Some((0xe0, 0x60, 0x5a)), BOLD),
            ("plate", (0xfa, 0xe7, 0xe6), Some((0x89, 0x42, 0x46)), BOLD),
        ];
        let mut highlights = Highlights::default();
        let mut hues = Hues::default();
        hues.set_palette(palette("#1e1e2e"), &mut highlights);
        assert!(hues.make("#e0605a", &mut highlights), "made");
        for (name, fg, bg, on) in shades {
            let style = highlights.get(&format!("Hue_{name}_e0605a"));
            assert_eq!((style.fg, style.bg, style.on), (Some(rgb_colour(fg)), bg.map(rgb_colour), on), "the shade {name}");
        }
    }

    #[test]
    fn the_name_of_a_clip_is_dark_on_a_light_background() {
        let shade = shades((0xe0, 0x60, 0x5a), &palette("#fdf6e3"))[1];
        assert_eq!(shade.fg, (0x22, 0x0e, 0x0e), "the title on a light background");
    }

    #[test]
    fn the_terminal_is_shown_its_own_form_of_a_color_of_the_palette_and_the_nearest_of_the_256_for_others() {
        let mut highlights = Highlights::default();
        let mut hues = Hues::default();
        assert!(!hues.make("#e0605a", &mut highlights), "no palette yet");
        let own = HashMap::from([("#e0605a".to_string(), Shown::Index(1))]);
        hues.set_palette(HuePalette { truecolor: false, shown_fg: own, ..palette("#1e1e2e") }, &mut highlights);
        assert!(hues.make("#e0605a", &mut highlights), "made");
        assert_eq!(highlights.get("Hue_fg_e0605a").fg, Some(Color::Indexed(1)), "the terminal's own red");
        assert_eq!(highlights.get("Hue_body_e0605a").bg, Some(Color::Indexed(nearest256(mix((0x1e, 0x1e, 0x2e), (0xe0, 0x60, 0x5a), 0.2)))), "the nearest of the 256");
        highlights.full_colour = true;
        assert_eq!(highlights.get("Hue_fg_e0605a").fg, Some(Color::Rgb(0xe0, 0x60, 0x5a)), "the 24-bit form for a window");
    }

    #[test]
    fn a_script_that_names_many_colors_gets_groups_for_a_bounded_number() {
        let mut highlights = Highlights::default();
        let mut hues = Hues::default();
        hues.set_palette(palette("#1e1e2e"), &mut highlights);
        let colour = |n: usize| format!("#{n:06x}");
        assert!((0..MADE_MAX).all(|n| hues.make(&colour(n), &mut highlights)), "the colors under the bound get groups");
        assert!(!hues.make(&colour(MADE_MAX), &mut highlights), "the next new color gets none");
        assert!(hues.make(&colour(0), &mut highlights), "a color that has groups still answers");
    }
}
