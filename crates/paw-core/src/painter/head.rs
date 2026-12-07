//! The head of the row of a part in the arrange view: the cells left of
//! the rule, as the default head of `runtime/lua/paw/heads.tl` draws them
//! with the pieces of `runtime/lua/paw/heads/pieces.tl`. Each piece and
//! the layout of its line keep the order of writes of the Lua code, so
//! that the cells are the same.

use paw_scene::cells::{Cells, Rect, Style, text_width};

use crate::model::AutoMode;

use super::{Decline, Look};

/// What the head of a part shows, read from the model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HeadFacts {
    pub name: String,
    pub volume: f64,
    pub pan: f64,
    pub flags: Flags,
    pub input: Inputs,
    pub automation: AutoMode,
    pub curves: Curves,
    /// The name of the part that the part plays into, when that is not
    /// the master.
    pub output: Option<String>,
    /// The name of the part that each send goes to, and its level in dB.
    pub sends: Vec<(String, f64)>,
    /// The names of the devices of the part, in order.
    pub devices: Vec<String>,
    /// The highlight group of the color of the part (`Hue_fg_<rrggbb>`).
    pub hue: String,
}

/// The inputs of a part: the line `input` of a tall head names any of
/// them, and the button `in` lights for an audio input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Inputs {
    #[default]
    None,
    Midi,
    /// An audio input, with or without a MIDI input.
    Audio,
}

/// The curve lanes of a part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Curves {
    #[default]
    None,
    /// Curve lanes, none of them on with points.
    Still,
    /// A curve lane is on and has points.
    Playing,
}

/// The switches of a part that the chips show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "the four switches of a part, each on or off by itself")]
pub(crate) struct Flags {
    pub mute: bool,
    pub solo: bool,
    pub armed: bool,
    pub monitor: bool,
}

/// A switch of a part: its letter, and its highlight group when it is on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flag {
    Mute,
    Solo,
    Armed,
    Monitor,
}

impl Flag {
    const ALL: [Flag; 4] = [Flag::Mute, Flag::Solo, Flag::Armed, Flag::Monitor];

    fn letter(self) -> &'static str {
        match self {
            Flag::Mute => "M",
            Flag::Solo => "S",
            Flag::Armed => "R",
            Flag::Monitor => "I",
        }
    }

    fn style(self) -> &'static str {
        match self {
            Flag::Mute => "Mute",
            Flag::Solo => "Solo",
            Flag::Armed => "Armed",
            Flag::Monitor => "Monitor",
        }
    }

    fn of(self, flags: Flags) -> bool {
        match self {
            Flag::Mute => flags.mute,
            Flag::Solo => flags.solo,
            Flag::Armed => flags.armed,
            Flag::Monitor => flags.monitor,
        }
    }
}

/// The width class of a head (`paw.heads.class_of`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Narrow,
    Default,
    Wide,
}

impl Class {
    fn of(width: i32) -> Self {
        match width {
            ..15 => Class::Narrow,
            23.. => Class::Wide,
            _ => Class::Default,
        }
    }
}

/// A rectangle of the cells of a row, as `buf:sub` makes it: where it
/// starts, its size, and the cells that a write in it can change.
#[derive(Clone, Copy)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    clip: Rect,
}

impl Area {
    fn sub(&self, x: i32, y: i32, w: i32, h: i32) -> Area {
        let (x, y, w, h) = (self.x + x, self.y + y, w.max(0), h.max(0));
        Area { x, y, w, clip: Rect { x, y, w, h }.intersect(&self.clip) }
    }
}

/// The cells of one row and the styles of the highlight groups by name.
struct Canvas<'a> {
    cells: &'a mut Cells,
    styles: &'a dyn Fn(&str) -> Style,
}

impl Canvas<'_> {
    fn text(&mut self, area: Area, x: i32, y: i32, text: &str, style: &str) {
        let style = (self.styles)(style);
        self.cells.text(area.clip, area.x + x, area.y + y, text, style);
    }

    fn fill(&mut self, area: Area, x: i32, y: i32, w: i32, h: i32, style: &str) {
        let style = (self.styles)(style);
        self.cells.fill(area.clip, Rect { x: area.x + x, y: area.y + y, w, h }, Some(' '), style);
    }

    /// The role `label`: `text` cut or filled to the width of the area.
    fn label(&mut self, area: Area, text: &str, style: &str, look: &Look) {
        let text = fit(text, area.w, &look.ellipsis);
        self.text(area, 0, 0, &text, style);
    }
}

/// `text` in `width` columns, as `paw.util.fit` makes it: filled with
/// spaces, or cut with the ellipsis in its last column.
pub(crate) fn fit(text: &str, width: i32, ellipsis: &str) -> String {
    let have = text_width(text);
    if have <= width {
        return format!("{text}{}", spaces(width - have));
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = text_width(ch.encode_utf8(&mut [0; 4]));
        if used + w > width - 1 {
            break;
        }
        out.push(ch);
        used += w;
    }
    format!("{out}{ellipsis}{}", spaces(width - used - 1))
}

fn spaces(count: i32) -> String {
    " ".repeat(usize::try_from(count).unwrap_or(0))
}

/// A volume in dB as few cells as it can: `-4.0`, `-inf`, `+2.5`.
pub(crate) fn db_text(db: f64) -> String {
    if db <= -100.0 {
        "-inf".to_string()
    } else if db > 0.05 {
        format!("+{db:.1}")
    } else {
        format!("{db:.1}")
    }
}

/// Where a pan from -1 to 1 points, in a few cells: `L30`, `C`, `R100`.
pub(crate) fn pan_text(pan: f64) -> String {
    let amount = (pan.abs() * 100.0 + 0.5).floor();
    if amount == 0.0 {
        return "C".to_string();
    }
    format!("{}{amount}", if pan < 0.0 { "L" } else { "R" })
}

/// What a part sends, in a few words: `↗ Reverb -9  ↗ Delay -12.5`.
fn sends_text(sends: &[(String, f64)], look: &Look) -> String {
    let one = |(name, level): &(String, f64)| format!("{} {name} {}", look.send, (level * 10.0 + 0.5).floor() / 10.0);
    sends.iter().map(one).collect::<Vec<_>>().join("  ")
}

/// A piece of a head (`paw.heads.piece`): what it shows and how it gives
/// way when a line is short of room.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Piece {
    Name,
    Volume,
    Automation,
    Chips,
    InputButton,
    Meter,
    Route,
    Sends,
    Input,
}

impl Piece {
    /// The piece with the lowest `keep` goes first from a short line.
    fn keep(self) -> i32 {
        match self {
            Piece::Name => 100,
            Piece::Chips => 80,
            Piece::Meter => 70,
            Piece::Route => 50,
            Piece::Input => 45,
            Piece::Automation | Piece::Sends => 40,
            Piece::Volume => 30,
            Piece::InputButton => 20,
        }
    }

    fn min(self) -> i32 {
        if self == Piece::Name { 5 } else { 1 }
    }

    /// Whether it stands in the first column of the head, clear of the
    /// margin.
    fn edge(self) -> bool {
        self == Piece::InputButton
    }

    fn shows_flags(self) -> bool {
        self == Piece::Chips
    }
}

/// A head as `render` gets it, with what the core reads back: the flags
/// that the pieces drawn show.
struct Head<'a> {
    facts: &'a HeadFacts,
    look: &'a Look,
    area: Area,
    width: i32,
    height: i32,
    class: Class,
    selected: bool,
    shown: bool,
}

impl Head<'_> {
    fn chips(&self) -> Vec<Flag> {
        let all = Flag::ALL.into_iter();
        match self.class {
            Class::Narrow => all.filter(|flag| flag.of(self.facts.flags)).collect(),
            _ => all.collect(),
        }
    }

    fn chip_gap(&self) -> i32 {
        i32::from(self.class == Class::Wide)
    }

    fn has(&self, piece: Piece) -> bool {
        match piece {
            Piece::Name | Piece::Chips | Piece::Meter | Piece::Route => true,
            Piece::Volume => self.height == 1 && self.class != Class::Narrow,
            Piece::Automation => self.facts.automation != AutoMode::Read || self.facts.curves != Curves::None,
            Piece::InputButton => self.class != Class::Narrow,
            Piece::Sends => !self.facts.sends.is_empty(),
            Piece::Input => self.facts.input != Inputs::None,
        }
    }

    /// The columns that a piece takes on a line before the last of the left.
    fn width_of(&self, piece: Piece) -> i32 {
        match piece {
            Piece::Volume => len(&db_text(self.facts.volume)),
            Piece::Automation => 1,
            Piece::Chips => {
                let n = len_of(self.chips().len());
                if n > 0 { n + self.chip_gap() * (n - 1) } else { 0 }
            }
            Piece::InputButton => 2,
            _ => piece.min(),
        }
    }

    /// `ctx:piece`: draw `piece` when it has something to show and room.
    fn piece(&mut self, canvas: &mut Canvas, piece: Piece, x: i32, y: i32, w: i32) -> Result<i32, Decline> {
        if y < 0 || y >= self.height || w < piece.min() || !self.has(piece) {
            return Ok(0);
        }
        self.shown |= piece.shows_flags();
        self.draw(canvas, piece, x, y, w)
    }

    fn need(&self, left: &[Piece], right: &[Piece]) -> i32 {
        let mut n = i32::from(!left.first().is_some_and(|p| p.edge()));
        for (i, p) in left.iter().enumerate() {
            n += if i + 1 < left.len() { self.width_of(*p) + 1 } else { p.min() };
        }
        n + right.iter().map(|p| self.width_of(*p) + 1).sum::<i32>() + 1
    }

    /// `ctx:line`: the pieces of the left from the margin, the pieces of
    /// the right from the right edge, the last column blank.
    fn line(&mut self, canvas: &mut Canvas, y: i32, left: &[Piece], right: &[Piece]) -> Result<(), Decline> {
        if y < 0 || y >= self.height {
            return Ok(());
        }
        let mut left: Vec<Piece> = left.iter().copied().filter(|p| self.has(*p)).collect();
        let mut right: Vec<Piece> = right.iter().copied().filter(|p| self.has(*p)).collect();
        while left.len() + right.len() > 1 && self.need(&left, &right) > self.width {
            let lowest = |side: &[Piece]| side.iter().enumerate().min_by_key(|(_, p)| p.keep()).map(|(i, p)| (i, p.keep()));
            match (lowest(&left), lowest(&right)) {
                (Some((i, l)), Some((_, r))) if l <= r => left.remove(i),
                (_, Some((i, _))) => right.remove(i),
                (Some((i, _)), None) => left.remove(i),
                (None, None) => break,
            };
        }
        let mut edge = self.width - 1;
        for piece in right.iter().rev() {
            let n = self.width_of(*piece);
            let used = self.piece(canvas, *piece, edge - n, y, n)?;
            if used > 0 {
                edge -= used + 1;
            }
        }
        let mut x = i32::from(!left.first().is_some_and(|p| p.edge()));
        for (i, piece) in left.iter().enumerate() {
            if i + 1 < left.len() {
                let used = self.piece(canvas, *piece, x, y, edge - x)?;
                if used > 0 {
                    x += used + 1;
                }
            } else {
                self.shown |= piece.shows_flags();
                self.draw(canvas, *piece, x, y, (edge - x).max(1))?;
            }
        }
        Ok(())
    }

    /// `heads.compose` of the lines of the default head.
    fn render(&mut self, canvas: &mut Canvas) -> Result<(), Decline> {
        self.line(canvas, 0, &[Piece::Name], &[Piece::Volume, Piece::Automation, Piece::Chips])?;
        if self.height <= 1 {
            return Ok(());
        }
        self.line(canvas, 1, &[Piece::InputButton, Piece::Meter], &[])?;
        let indent = if self.class == Class::Narrow { 1 } else { 3 };
        let mut y = 2;
        for piece in [Piece::Route, Piece::Sends, Piece::Input] {
            if y >= self.height {
                return Ok(());
            }
            if self.piece(canvas, piece, indent, y, self.width - 1 - indent)? > 0 {
                y += 1;
            }
        }
        Ok(())
    }

    fn draw(&mut self, canvas: &mut Canvas, piece: Piece, x: i32, y: i32, w: i32) -> Result<i32, Decline> {
        let (area, facts, look) = (self.area, self.facts, self.look);
        Ok(match piece {
            Piece::Name => {
                let name = if text_width(&facts.name) > w { fit(&facts.name, w, &look.ellipsis) } else { facts.name.clone() };
                let style = if self.selected { "PartNameSel" } else { "PartName" };
                canvas.label(area.sub(x, y, w, 1), &name, style, look);
                w
            }
            Piece::Volume => {
                let volume = db_text(facts.volume);
                canvas.text(area, x, y, &volume, "PartInfo");
                len(&volume)
            }
            Piece::Automation => self.automation(canvas, x, y),
            Piece::Chips => {
                let (list, gap) = (self.chips(), self.chip_gap());
                for (i, flag) in list.iter().enumerate() {
                    let style = if flag.of(facts.flags) { flag.style() } else { "FlagOff" };
                    canvas.text(area.sub(x + len_of(i) * (1 + gap), y, 1, 1), 0, 0, flag.letter(), style);
                }
                let n = len_of(list.len());
                if n > 0 { n + gap * (n - 1) } else { 0 }
            }
            Piece::InputButton => {
                let style = if facts.input == Inputs::Audio { "Input" } else { "PartIndex" };
                canvas.text(area.sub(x, y, 2, 1), 0, 0, &fit("in", 2, &look.ellipsis), style);
                2
            }
            Piece::Meter => self.meter(canvas, x, y, w),
            Piece::Route => self.route(canvas, x, y, w),
            Piece::Sends => {
                let text = sends_text(&facts.sends, look);
                let text = if text_width(&text) > w { fit(&text, w, &look.ellipsis) } else { text };
                words(canvas, area, x, y, &text, "PartInfo", look);
                w
            }
            Piece::Input => return Err(Decline::InputLine),
        })
    }

    fn automation(&self, canvas: &mut Canvas, x: i32, y: i32) -> i32 {
        let mode = self.facts.automation;
        let letter = match mode {
            AutoMode::Read => "A",
            AutoMode::Touch => "T",
            AutoMode::Latch => "L",
            AutoMode::Write => "W",
            AutoMode::Off => "-",
        };
        let style = match mode {
            AutoMode::Touch | AutoMode::Latch | AutoMode::Write => "Armed",
            AutoMode::Read if self.facts.curves == Curves::Playing => "Automation",
            _ => "PartIndex",
        };
        canvas.text(self.area, x, y, letter, style);
        1
    }

    /// The meter at rest, the volume at its end. The levels are not drawn
    /// here: a row that sounds is declined.
    fn meter(&self, canvas: &mut Canvas, x: i32, y: i32, w: i32) -> i32 {
        let volume = db_text(self.facts.volume);
        let at = x + w - len(&volume);
        if at - 1 > x {
            let rail = self.area.sub(x, y, at - 1 - x, 1);
            for cell in 0..rail.w {
                canvas.text(rail, cell, 0, &self.look.meter_off, "MeterOff");
            }
        }
        canvas.text(self.area, at, y, &volume, if self.selected { "Bright" } else { "PartInfo" });
        w
    }

    /// The pan, then the devices that the sound goes through, and the
    /// part that it goes out to at the right.
    fn route(&self, canvas: &mut Canvas, x: i32, y: i32, w: i32) -> i32 {
        let (area, facts, look) = (self.area, self.facts, self.look);
        let right = x + w;
        let narrow = self.class == Class::Narrow;
        let pan = pan_text(facts.pan);
        let mut at = x;
        if !(narrow && pan == "C") {
            let knob = area.sub(at, y, len(&pan).max(3), 1);
            canvas.text(knob, 0, 0, &fit(&pan, knob.w, &look.ellipsis), if pan == "C" { "PartIndex" } else { "PartInfo" });
            at += if narrow { len(&pan) + 1 } else { (len(&pan) + 1).max(4) };
        }
        let mut room = right - at;
        if let Some(name) = &facts.output {
            let mut out = format!("{} {name}", look.out);
            if text_width(&out) > room - 2 {
                out = fit(&out, (room - 2).max(1), &look.ellipsis);
            }
            let out_w = text_width(&out);
            words(canvas, area, right - out_w, y, &out, "PartInfo", look);
            room -= out_w + 1;
        }
        let devices = facts.devices.join(&format!(" {} ", look.chain));
        if !devices.is_empty() && room > 2 {
            let devices = if text_width(&devices) > room { fit(&devices, room, &look.ellipsis) } else { devices };
            words(canvas, area, at, y, &devices, "PartRoute", look);
        }
        w
    }
}

/// Words on a head: the role `label` as wide as the words.
fn words(canvas: &mut Canvas, area: Area, x: i32, y: i32, text: &str, style: &str, look: &Look) {
    canvas.label(area.sub(x, y, text_width(text).max(1), 1), text, style, look);
}

/// The length in bytes, as `#` of Lua gives it, of a text that is ASCII.
fn len(text: &str) -> i32 {
    len_of(text.len())
}

fn len_of(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// The cells of the head of a part's row, `width` columns wide (the stripe
/// and the head, without the rule) and `height` rows tall.
pub(crate) struct HeadPaint<'a> {
    pub facts: &'a HeadFacts,
    pub look: &'a Look,
    pub width: u16,
    pub height: u16,
    pub selected: bool,
}

impl HeadPaint<'_> {
    /// Draw the cells as `paw.heads.draw` draws them: the ground of the
    /// headers, the frame with the stripe, the default head, then the lit
    /// flags of the switches that the head did not show.
    ///
    /// # Errors
    ///
    /// The head shows what the painter cannot draw.
    pub(crate) fn cells(&self, styles: &dyn Fn(&str) -> Style) -> Result<Cells, Decline> {
        let mut cells = Cells::new(self.width, self.height);
        let mut canvas = Canvas { cells: &mut cells, styles };
        let (width, height) = (i32::from(self.width), i32::from(self.height));
        let row = Area { x: 0, y: 0, w: width, clip: Rect { x: 0, y: 0, w: width, h: height } };
        canvas.fill(row, 0, 0, width, height, "PartHeader");
        canvas.fill(row, 0, 0, width, height, if self.selected { "PartHeaderSel" } else { "PartHeader" });
        let stripe = if self.selected { &self.look.stripe_sel } else { &self.look.stripe };
        for line in 0..height {
            canvas.text(row, 0, line, stripe, &self.facts.hue);
        }
        let mut head = Head {
            facts: self.facts,
            look: self.look,
            area: row.sub(1, 0, width - 1, height),
            width: width - 1,
            height,
            class: Class::of(width - 1),
            selected: self.selected,
            shown: false,
        };
        head.render(&mut canvas)?;
        let lit: Vec<Flag> = Flag::ALL.into_iter().filter(|flag| flag.of(self.facts.flags) && !head.shown).collect();
        let at = head.width - 1 - len_of(lit.len());
        for (i, flag) in lit.iter().enumerate() {
            canvas.text(head.area.sub(at + len_of(i), 0, 1, 1), 0, 0, flag.letter(), flag.style());
        }
        Ok(cells)
    }
}
