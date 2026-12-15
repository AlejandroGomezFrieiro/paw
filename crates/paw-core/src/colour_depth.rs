//! How many colors the terminal shows (`paw.opt.termcolors`), and the form
//! that a color and a highlight group take at that depth.
//!
//! The theme gives each group in 24-bit color. The kernel makes the form of
//! the terminal here, in one place, for the groups of Lua and for the
//! shades of the parts. The graphical window keeps the 24-bit form.
//!
//! A color goes to the nearest color of the depth by perception: the
//! distance in the Oklab space. A set of colors that must stay apart (the
//! colors of the parts) gets one different color for each of its members.
//!
//! A group can have a cue: its form where colors are few (16 or none). At
//! 16 colors the cue takes the place of the group. With no color, only the
//! attributes of the cue show. So a cursor or a selection that the theme
//! shows by a background has a mark that needs no color.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::LazyLock;

use paw_scene::cells::{Color, Style, rgb};

use crate::grid::Twins;

/// A color by its channels.
pub(crate) type Rgb = (u8, u8, u8);

/// How many colors the terminal shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Depth {
    /// Each 24-bit color.
    #[default]
    Full,
    /// The 256 colors of xterm: the 16, a cube of 6x6x6 and 24 grays.
    Ansi256,
    /// The 16 colors of the terminal.
    Ansi16,
    /// No color: the terminal's own foreground and background, and the
    /// attributes (`NO_COLOR`).
    Mono,
}

impl FromStr for Depth {
    type Err = String;

    fn from_str(text: &str) -> Result<Depth, String> {
        match text {
            "24bit" => Ok(Depth::Full),
            "256" => Ok(Depth::Ansi256),
            "16" => Ok(Depth::Ansi16),
            "none" => Ok(Depth::Mono),
            other => Err(format!("no color depth `{other}`: 24bit, 256, 16 or none")),
        }
    }
}

impl Depth {
    /// Whether a group shows its cue in place of itself.
    fn uses_cues(self) -> bool {
        matches!(self, Depth::Ansi16 | Depth::Mono)
    }
}

/// A color in the Oklab space: lightness, then two axes of hue.
#[derive(Clone, Copy, Debug)]
struct Oklab(f64, f64, f64);

impl Oklab {
    fn of((r, g, b): Rgb) -> Oklab {
        let linear = |channel: u8| {
            let c = f64::from(channel) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let (r, g, b) = (linear(r), linear(g), linear(b));
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        Oklab(
            0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
            1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
            0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
        )
    }

    fn distance(self, other: Oklab) -> f64 {
        (self.0 - other.0).powi(2) + (self.1 - other.1).powi(2) + (self.2 - other.2).powi(2)
    }

    /// How far the color is from a gray.
    fn chroma(self) -> f64 {
        self.1.hypot(self.2)
    }
}

/// The chroma over which a member of a set that stays apart does not take
/// a gray: a color of a part keeps a hue.
const HUED: f64 = 0.05;

/// The chroma under which a color is a gray. The grays of the theme have a
/// tint of blue under it, and its browns and the color of the cursor's row
/// are over it.
const GRAY: f64 = 0.035;

/// The grays of the terminal's 16: black, gray, white and bright white. At
/// 16 colors a gray goes to one of these, because the nearest other color
/// of a dark gray is often blue.
const SIXTEEN_GRAYS: [u8; 4] = [0, 7, 8, 15];

/// A color that the terminal shows by its index.
#[derive(Clone, Copy, Debug)]
struct Choice {
    index: u8,
    lab: Oklab,
    gray: bool,
}

/// The colors 16 to 255 of xterm: the cube and the grays.
static CUBE_AND_GRAYS: LazyLock<Vec<Choice>> = LazyLock::new(|| (16..=255).map(|index| choice(index, rgb(Color::Indexed(index), (0, 0, 0)))).collect());

/// The 16 colors that xterm shows by default.
static XTERM_SIXTEEN: LazyLock<[Rgb; 16]> = LazyLock::new(|| {
    let mut out = [(0, 0, 0); 16];
    for (slot, index) in out.iter_mut().zip(0..) {
        *slot = rgb(Color::Indexed(index), (0, 0, 0));
    }
    out
});

fn choice(index: u8, colour: Rgb) -> Choice {
    let (r, g, b) = colour;
    Choice { index, lab: Oklab::of(colour), gray: r == g && g == b }
}

/// The index of the choice nearest to `colour`; the lowest index of two
/// at the same distance.
fn nearest(choices: &[Choice], colour: Rgb) -> u8 {
    let lab = Oklab::of(colour);
    choices.iter().min_by(|a, b| a.lab.distance(lab).total_cmp(&b.lab.distance(lab))).map_or(0, |choice| choice.index)
}

/// One different color of the 256 for each member of `set`: the pairs
/// nearest by perception go first, and a member of hue takes no gray.
fn assign_apart(set: &[Rgb]) -> HashMap<Rgb, u8> {
    let labs: Vec<Oklab> = set.iter().map(|&colour| Oklab::of(colour)).collect();
    let mut pairs: Vec<(f64, usize, u8)> = Vec::with_capacity(set.len() * CUBE_AND_GRAYS.len());
    for (member, lab) in labs.iter().enumerate() {
        let hued = lab.chroma() > HUED;
        for choice in CUBE_AND_GRAYS.iter().filter(|choice| !(hued && choice.gray)) {
            pairs.push((choice.lab.distance(*lab), member, choice.index));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut taken = HashSet::new();
    let mut out = HashMap::new();
    for (_, member, index) in pairs {
        if out.len() == set.len() {
            break;
        }
        if !out.contains_key(&set[member]) && !taken.contains(&index) {
            taken.insert(index);
            out.insert(set[member], index);
        }
    }
    out
}

/// The colors that a search of the nearest color picks from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Choices {
    /// The colors 16 to 255: the cube and the grays.
    CubeAndGrays,
    /// The first `n` of the terminal's 16.
    Sixteen(u8),
}

/// A search of the nearest color: the choices, the color, and the index
/// that the result must not be.
type Search = (Choices, Rgb, Option<u8>);

/// The depth of the terminal and what it needs to make the form of a
/// color: the 16 colors of the terminal, and the colors that stay apart.
#[derive(Debug)]
pub(crate) struct ColourDepth {
    depth: Depth,
    /// The 16 colors as the terminal shows them: its own when it said
    /// them, else those of xterm.
    sixteen: Vec<Choice>,
    /// The same 16 colors by their channels.
    sixteen_rgb: [Rgb; 16],
    /// Whether the terminal shows the bright colors 8 to 15 as a
    /// background. When it does not, a background at 16 colors takes one
    /// of the first 8.
    bright_backgrounds: bool,
    /// The color of the 256 for each color that stays apart
    /// (`keep_apart`).
    apart: HashMap<Rgb, u8>,
    /// The result of each search of the nearest color. Cleared when the
    /// choices change (`set`).
    found: RefCell<HashMap<Search, u8>>,
    /// The twin of each index ([`ColourDepth::twin`]), made again when the
    /// choices change (`set`).
    twins: Twins,
}

impl Default for ColourDepth {
    fn default() -> ColourDepth {
        ColourDepth::new(Depth::Full, None)
    }
}

impl ColourDepth {
    /// The depth `depth` on a terminal whose 16 colors are `sixteen`, when
    /// it said them.
    pub(crate) fn new(depth: Depth, sixteen: Option<[Rgb; 16]>) -> ColourDepth {
        let mut out = ColourDepth { depth, sixteen: Vec::new(), sixteen_rgb: *XTERM_SIXTEEN, bright_backgrounds: true, apart: HashMap::new(), found: RefCell::default(), twins: Twins::default() };
        out.set(depth, sixteen);
        out
    }

    /// Show the depth `depth` on a terminal whose 16 colors are `sixteen`.
    /// The colors that stay apart stay.
    pub(crate) fn set(&mut self, depth: Depth, sixteen: Option<[Rgb; 16]>) {
        let colours = sixteen.unwrap_or(*XTERM_SIXTEEN);
        self.sixteen = colours.iter().zip(0..).map(|(&colour, index)| choice(index, colour)).collect();
        self.sixteen_rgb = colours;
        self.depth = depth;
        self.found.get_mut().clear();
        self.twins = if self.has_twins() { Twins::new(std::array::from_fn(|index| u8::try_from(index).ok().and_then(|index| self.twin(index)))) } else { Twins::default() };
    }

    /// The twin of each index, for a frontend to show text on its own
    /// color ([`crate::grid::Twins`]).
    pub(crate) fn twins(&self) -> &Twins {
        &self.twins
    }

    /// Let a background at 16 colors take the bright colors 8 to 15, or
    /// only the first 8 (the console of Linux).
    pub(crate) fn set_bright_backgrounds(&mut self, bright: bool) {
        self.bright_backgrounds = bright;
    }

    /// Give each member of each of `sets` a color of the 256 that no other
    /// member of its set has. A color in two sets takes the color of the
    /// first.
    pub(crate) fn keep_apart(&mut self, sets: &[Vec<Rgb>]) {
        self.apart.clear();
        for set in sets {
            for (colour, index) in assign_apart(set) {
                self.apart.entry(colour).or_insert(index);
            }
        }
    }

    /// The form of `colour` at this depth, as the color of text.
    pub(crate) fn colour(&self, colour: Color) -> Color {
        self.shown(colour, Choices::Sixteen(16), None)
    }

    /// The form of a group at this depth: `style`, or its `cue` where colors
    /// are few, with the colors of this depth. A text color that the depth
    /// would make the same as the background takes the nearest other color.
    pub(crate) fn style(&self, style: Style, cue: Option<Style>) -> Style {
        let shown = match cue {
            Some(cue) if self.depth.uses_cues() => cue,
            _ => style,
        };
        let bg = shown.bg.map(|c| self.shown(c, Choices::Sixteen(if self.bright_backgrounds { 16 } else { 8 }), None));
        let avoid = match bg {
            Some(Color::Indexed(index)) => Some(index),
            _ => None,
        };
        Style { fg: shown.fg.map(|c| self.shown(c, Choices::Sixteen(16), avoid)), bg, ..shown }
    }

    /// Whether text can land on its own color at this depth, and
    /// [`ColourDepth::twin`] gives it another.
    fn has_twins(&self) -> bool {
        matches!(self.depth, Depth::Ansi256 | Depth::Ansi16)
    }

    /// The color for text of the color `index` on a background of the same
    /// index: the nearest other color of the depth. None where the depth
    /// does not show `index`.
    pub(crate) fn twin(&self, index: u8) -> Option<u8> {
        match self.depth {
            Depth::Full | Depth::Mono => None,
            Depth::Ansi16 => self.sixteen_rgb.get(usize::from(index)).map(|&colour| self.nearest(Choices::Sixteen(16), colour, Some(index))),
            Depth::Ansi256 => {
                let colour = if index < 16 { self.sixteen_rgb[usize::from(index)] } else { rgb(Color::Indexed(index), (0, 0, 0)) };
                Some(self.nearest(Choices::CubeAndGrays, colour, Some(index)))
            }
        }
    }

    /// The form of `colour` at this depth, from `sixteen` at 16 colors, and
    /// never the index `avoid`.
    fn shown(&self, colour: Color, sixteen: Choices, avoid: Option<u8>) -> Color {
        let free = |index: u8| Some(index) != avoid;
        let found = match (self.depth, colour) {
            (Depth::Full, _) | (_, Color::Default) => return colour,
            (Depth::Mono, _) => return Color::Default,
            (Depth::Ansi256, Color::Indexed(index)) if free(index) => index,
            (Depth::Ansi256, Color::Rgb(r, g, b)) => match self.apart.get(&(r, g, b)) {
                Some(&index) if free(index) => index,
                _ => self.nearest(Choices::CubeAndGrays, (r, g, b), avoid),
            },
            (Depth::Ansi256, _) => self.nearest(Choices::CubeAndGrays, rgb(colour, (0, 0, 0)), avoid),
            (Depth::Ansi16, Color::Indexed(index)) if index < self.count(sixteen) && free(index) => index,
            (Depth::Ansi16, _) => self.nearest(sixteen, rgb(colour, (0, 0, 0)), avoid),
        };
        Color::Indexed(found)
    }

    fn count(&self, choices: Choices) -> u8 {
        match choices {
            Choices::CubeAndGrays => 0,
            Choices::Sixteen(count) => count,
        }
    }

    /// The nearest of `choices` to `colour` that is not `avoid`, searched
    /// once for each depth. Of the terminal's 16, a gray takes one of its
    /// grays ([`SIXTEEN_GRAYS`]).
    fn nearest(&self, choices: Choices, colour: Rgb, avoid: Option<u8>) -> u8 {
        *self.found.borrow_mut().entry((choices, colour, avoid)).or_insert_with(|| {
            let list: &[Choice] = match choices {
                Choices::CubeAndGrays => &CUBE_AND_GRAYS,
                Choices::Sixteen(count) => &self.sixteen[..usize::from(count)],
            };
            let gray_only = matches!(choices, Choices::Sixteen(_)) && Oklab::of(colour).chroma() < GRAY;
            let open: Vec<Choice> = list
                .iter()
                .filter(|choice| Some(choice.index) != avoid && (!gray_only || SIXTEEN_GRAYS.contains(&choice.index)))
                .copied()
                .collect();
            nearest(&open, colour)
        })
    }
}

#[cfg(test)]
mod tests {
    use paw_scene::cells::{BOLD, REVERSE};

    use super::*;

    #[test]
    fn the_nearest_of_the_256_colors_is_nearest_by_perception() {
        let cases = [
            ((0xff, 0x00, 0x00), 196, "pure red is in the cube"),
            ((0x5f, 0xaf, 0xd7), 74, "a color of the cube is itself"),
            ((0x10, 0x12, 0x16), 233, "a near-black gray is a gray"),
            ((0x8a, 0x91, 0xa3), 246, "a cool gray stays gray"),
            ((0xe0, 0x60, 0x5a), 167, "a coral stays a coral"),
        ];
        for (colour, index, what) in cases {
            let (r, g, b) = colour;
            assert_eq!(ColourDepth::new(Depth::Ansi256, None).colour(Color::Rgb(r, g, b)), Color::Indexed(index), "{what}");
        }
    }

    #[test]
    fn a_group_takes_the_form_of_each_depth() {
        let cursor = Style { fg: Some(Color::Rgb(0x10, 0x12, 0x16)), bg: Some(Color::Rgb(0x6a, 0xa9, 0xe9)), on: 0, off: 0 };
        let cue = Style { fg: Some(Color::Indexed(4)), bg: None, on: REVERSE | BOLD, off: 0 };
        let cases = [
            (Depth::Full, None, cursor),
            (Depth::Full, Some(cue), cursor),
            (Depth::Ansi256, Some(cue), Style { fg: Some(Color::Indexed(233)), bg: Some(Color::Indexed(75)), ..cursor }),
            (Depth::Ansi16, None, Style { fg: Some(Color::Indexed(0)), bg: Some(Color::Indexed(14)), ..cursor }),
            (Depth::Ansi16, Some(cue), cue),
            (Depth::Mono, None, Style { fg: Some(Color::Default), bg: Some(Color::Default), ..cursor }),
            (Depth::Mono, Some(cue), Style { fg: Some(Color::Default), ..cue }),
        ];
        for (depth, cue, want) in cases {
            assert_eq!(ColourDepth::new(depth, None).style(cursor, cue), want, "{depth:?} with the cue {cue:?}");
        }
    }

    #[test]
    fn at_16_colors_a_color_goes_to_the_nearest_of_the_terminals_own_16() {
        let mut own = *XTERM_SIXTEEN;
        own[4] = (0xff, 0x80, 0x00);
        let depth = ColourDepth::new(Depth::Ansi16, Some(own));
        assert_eq!(depth.colour(Color::Rgb(0xf0, 0x80, 0x10)), Color::Indexed(4), "the terminal's 4 is orange");
        assert_eq!(depth.colour(Color::Indexed(196)), Color::Indexed(9), "a color of the 256 too");
        assert_eq!(depth.colour(Color::Indexed(3)), Color::Indexed(3), "one of the 16 stays");
    }

    #[test]
    fn text_never_takes_the_color_of_its_background() {
        let faint = Color::Rgb(0x56, 0x5d, 0x6d);
        let bg_hl = Color::Rgb(0x20, 0x24, 0x2d);
        let line = Color::Rgb(0x1b, 0x1f, 0x26);
        let screen = Color::Rgb(0x10, 0x12, 0x16);
        let cases = [
            (Depth::Ansi16, faint, bg_hl),
            (Depth::Ansi16, line, screen),
            (Depth::Ansi16, Color::Indexed(8), Color::Indexed(8)),
            (Depth::Ansi256, line, screen),
            (Depth::Ansi256, screen, screen),
            (Depth::Ansi256, Color::Indexed(60), Color::Indexed(60)),
        ];
        let got: Vec<(Option<Color>, Option<Color>)> = cases
            .iter()
            .map(|&(depth, fg, bg)| {
                let style = ColourDepth::new(depth, None).style(Style { fg: Some(fg), bg: Some(bg), on: 0, off: 0 }, None);
                (style.fg, style.bg)
            })
            .collect();
        let want = [(7, 8), (8, 0), (7, 8), (234, 233), (234, 233), (241, 60)].map(|(fg, bg)| (Some(Color::Indexed(fg)), Some(Color::Indexed(bg))));
        assert_eq!(got, want, "the text and the background of each pair");
    }

    #[test]
    fn text_on_its_own_color_takes_the_nearest_other_one() {
        let twins = |depth| [8, 0, 60, 233].map(|index| ColourDepth::new(depth, None).twin(index));
        assert_eq!(twins(Depth::Ansi16), [Some(7), Some(8), None, None], "at 16 colors, of the 16 only");
        assert_eq!(twins(Depth::Ansi256), [Some(241), Some(16), Some(241), Some(234)], "at 256 colors");
        assert_eq!(twins(Depth::Full), [None; 4], "in 24-bit color");
    }

    #[test]
    fn at_16_colors_a_gray_takes_a_gray_of_the_16_and_a_hue_keeps_its_hue() {
        let theme = [(0x10, 0x12, 0x16), (0x20, 0x24, 0x2d), (0x2c, 0x32, 0x40), (0x56, 0x5d, 0x6d), (0x8a, 0x91, 0xa3), (0xc9, 0xce, 0xd8), (0x66, 0x66, 0x66)].map(|(r, g, b)| Color::Rgb(r, g, b));
        let depth = ColourDepth::new(Depth::Ansi16, None);
        for colour in theme.into_iter().chain([Color::Indexed(8), Color::Indexed(0)]) {
            for avoid in [None, Some(0), Some(7), Some(8), Some(15)] {
                let Color::Indexed(index) = depth.shown(colour, Choices::Sixteen(16), avoid) else { panic!("{colour:?} has no index") };
                assert!(SIXTEEN_GRAYS.contains(&index) && Some(index) != avoid, "{colour:?} not on {avoid:?} takes {index}");
            }
        }
        let blue = depth.shown(Color::Rgb(0x6a, 0xa9, 0xe9), Choices::Sixteen(16), Some(14));
        assert!(!matches!(blue, Color::Indexed(index) if SIXTEEN_GRAYS.contains(&index)), "a blue not on its cyan keeps a hue: {blue:?}");
        let mut console = ColourDepth::new(Depth::Ansi16, None);
        console.set_bright_backgrounds(false);
        let well = console.style(Style { fg: None, bg: Some(Color::Rgb(0x56, 0x5d, 0x6d)), on: 0, off: 0 }, None).bg;
        assert!(matches!(well, Some(Color::Indexed(0 | 7))), "of the first 8, a gray background takes black or white: {well:?}");
    }

    #[test]
    fn a_terminal_with_no_bright_backgrounds_gets_one_of_the_first_8() {
        let gray = Style { fg: Some(Color::Indexed(15)), bg: Some(Color::Rgb(0x2a, 0x2a, 0x2a)), on: 0, off: 0 };
        let mut depth = ColourDepth::new(Depth::Ansi16, None);
        assert_eq!(depth.style(gray, None).bg, Some(Color::Indexed(8)), "a bright gray where the terminal shows it");
        depth.set_bright_backgrounds(false);
        assert_eq!(depth.style(gray, None).bg, Some(Color::Indexed(0)), "else black");
        assert_eq!(depth.style(Style { bg: Some(Color::Indexed(12)), ..gray }, None).bg, Some(Color::Indexed(4)), "and blue for bright blue");
    }

    #[test]
    fn a_depth_has_a_name() {
        assert_eq!(["24bit", "256", "16", "none"].map(|name| name.parse::<Depth>()), [Ok(Depth::Full), Ok(Depth::Ansi256), Ok(Depth::Ansi16), Ok(Depth::Mono)]);
        assert!("8".parse::<Depth>().is_err(), "an unknown depth");
    }
}
