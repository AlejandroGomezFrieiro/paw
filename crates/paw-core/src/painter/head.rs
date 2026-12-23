//! The head of the row of a part in the arrange view: the cells left of
//! the rule, as the default head of `runtime/lua/paw/heads.tl` draws them
//! with the pieces of `runtime/lua/paw/heads/pieces.tl`. Each piece and
//! the layout of its line keep the order of writes of the Lua code, so
//! that the cells are the same.

use paw_scene::cells::{Cells, Rect, Style, fit, text_width};

use crate::cast;
use crate::model::AutoMode;

use super::canvas::{Area, Canvas};
use super::{Decline, KindShown, Look};

/// What the head of a part shows, read from the model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HeadFacts {
    pub name: String,
    pub role: HeadRole,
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
    /// What the part takes in, as the line `input` names it
    /// (`paw.audio.label`).
    pub input_label: Option<String>,
    /// What the head shows of the kind of the part.
    pub kind: Option<KindShown>,
    /// How the part is frozen (`paw.freeze.state`).
    pub frozen: Option<Frozen>,
    /// The names of the parts that a VCA moves, in the order of the part
    /// list, with a space between them; empty for a part that is no VCA.
    pub members: String,
}

/// How a part is frozen: it plays its own file, or it is held inside a
/// frozen group (`paw.freeze.state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Frozen {
    Frozen,
    Held,
}

impl Frozen {
    /// The state that `freeze_played` gives, as a word.
    pub(crate) fn of(word: &str) -> Option<Self> {
        match word {
            "frozen" => Some(Self::Frozen),
            "held" => Some(Self::Held),
            _ => None,
        }
    }
}

/// What a part is to its head (`paw.head_kind`): a strip, a bus that
/// `fed` sends feed, or a folder with how many of its parts are muted and
/// soloed. A strip has the chips `M S R I` and the button of its input; a
/// bus has `M S` and the word `bus`; a folder has `M S` (in lower case
/// when only some of its parts have the switch), the word `sum`, and no
/// meter and no route. A VCA over `members` parts has `M S`, the word
/// `vca`, and the names of its members on the line of the route.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum HeadRole {
    Strip,
    /// A strip that is the return row of a subproject: its lane of blocks
    /// does not record (`paw.head_kind.records`).
    Return,
    Bus { fed: usize },
    Vca { members: usize },
    Folder { mute: Share, solo: Share },
}

/// How many of the parts of a folder have a switch on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Share {
    None,
    Some,
    All,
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

/// The volume of a part that nothing moved, as [`db_text`] writes it.
const DEFAULT_VOLUME: &str = "0.0";

/// A volume in dB as few cells as it can: `-4.0`, `-inf`, `+2.5`.
fn db_text(db: f64) -> String {
    if db <= -100.0 {
        "-inf".to_string()
    } else if db > 0.05 {
        format!("+{db:.1}")
    } else {
        format!("{db:.1}")
    }
}

/// Where a pan from -1 to 1 points, in a few cells: `L30`, `C`, `R100`.
fn pan_text(pan: f64) -> String {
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
    /// The letter of the kind of the part (`badge`).
    Badge,
    Name,
    Volume,
    /// `F` on a frozen part, `f` on a part held inside a frozen group.
    Bake,
    Automation,
    Chips,
    InputButton,
    Meter,
    Route,
    Sends,
    Input,
    /// The word of a head that is no strip (`head_word`).
    Word,
}

impl Piece {
    /// The piece with the lowest `keep` goes first from a short line.
    fn keep(self) -> i32 {
        match self {
            Piece::Name => 100,
            Piece::Badge => 90,
            Piece::Chips => 80,
            Piece::Meter => 70,
            Piece::Bake => 60,
            Piece::Route => 50,
            Piece::Input => 45,
            Piece::Automation | Piece::Sends => 40,
            Piece::Volume => 30,
            Piece::InputButton | Piece::Word => 20,
        }
    }

    fn min(self) -> i32 {
        if self == Piece::Name { 5 } else { 1 }
    }

    /// Whether it stands in the first column of the head, clear of the
    /// margin.
    fn edge(self) -> bool {
        matches!(self, Piece::InputButton | Piece::Word | Piece::Badge)
    }

    fn shows_flags(self) -> bool {
        self == Piece::Chips
    }
}

/// What a press on a cell of a head does (`paw.heads.gestures`): a switch
/// of the part, the input menu, the volume, the clip light of the meter,
/// the pan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Gesture {
    Mute,
    Solo,
    Armed,
    Monitor,
    Input,
    Volume,
    Peak,
    Pan,
}

impl From<Flag> for Gesture {
    fn from(flag: Flag) -> Self {
        match flag {
            Flag::Mute => Gesture::Mute,
            Flag::Solo => Gesture::Solo,
            Flag::Armed => Gesture::Armed,
            Flag::Monitor => Gesture::Monitor,
        }
    }
}

/// The cells of a head that a press reaches, in the columns and lines of
/// the head after its stripe, and what the press does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    pub rect: Rect,
    pub gesture: Gesture,
}

/// The heads that the painter draws: the default head of a part, and the
/// head of the master (`runtime/lua/paw/heads/default.tl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeadKind {
    Part,
    Master,
}

/// A head as `render` gets it, with what the core reads back: the flags
/// that the pieces drawn show, the cells that a press reaches, and where
/// the meter is.
struct Head<'a> {
    facts: &'a HeadFacts,
    look: &'a Look,
    area: Area,
    width: i32,
    height: i32,
    class: Class,
    kind: HeadKind,
    selected: bool,
    shown: bool,
    hits: Vec<Hit>,
    meter: Option<Rect>,
    input: Option<Rect>,
    name_at: Option<i32>,
    name_end: i32,
}

impl Head<'_> {
    fn hit(&mut self, x: i32, y: i32, w: i32, gesture: Gesture) {
        self.hits.push(Hit { rect: Rect { x, y, w, h: 1 }, gesture });
    }

    fn chips(&self) -> Vec<Flag> {
        let all = match self.facts.role {
            HeadRole::Strip => &Flag::ALL[..],
            HeadRole::Return | HeadRole::Bus { .. } | HeadRole::Vca { .. } | HeadRole::Folder { .. } => &Flag::ALL[..2],
        };
        match self.class {
            Class::Narrow => all.iter().copied().filter(|flag| self.on(*flag).0).collect(),
            _ => all.to_vec(),
        }
    }

    /// Whether the chip of `flag` is lit, and whether only some of the
    /// parts of a folder have it (`paw.head_kind.chip`).
    fn on(&self, flag: Flag) -> (bool, bool) {
        let share = match (self.facts.role, flag) {
            (HeadRole::Folder { mute, .. }, Flag::Mute) => mute,
            (HeadRole::Folder { solo, .. }, Flag::Solo) => solo,
            _ => return (flag.of(self.facts.flags), false),
        };
        (share != Share::None, share == Share::Some)
    }

    /// The word of a head that is no strip: `bus`, `bus ←2` for a bus that
    /// two sends feed, `vca 3` for a VCA over three parts, `sum` for a
    /// folder.
    fn word(&self) -> Option<String> {
        match self.facts.role {
            HeadRole::Strip | HeadRole::Return => None,
            HeadRole::Bus { fed: 0 } => Some("bus".to_owned()),
            HeadRole::Bus { fed } => Some(format!("bus {}{fed}", self.look.send_in)),
            HeadRole::Vca { members } => Some(format!("vca {members}")),
            HeadRole::Folder { .. } => Some("sum".to_owned()),
        }
    }

    /// The columns of the badge: the letter alone on a narrow head, else a
    /// column in from the stripe and the letter.
    fn badge_width(&self) -> i32 {
        if self.class == Class::Narrow { 1 } else { 2 }
    }

    /// Whether the head draws a piece whose value is `set`: a switch that
    /// is off and a value at its default show only on the row of the
    /// cursor, so that the other rows show only what is set.
    fn shows(&self, set: bool) -> bool {
        set || self.selected
    }

    fn chip_gap(&self) -> i32 {
        i32::from(self.class == Class::Wide)
    }

    fn has(&self, piece: Piece) -> bool {
        match piece {
            Piece::Name => true,
            Piece::Badge => matches!(self.facts.kind, Some(KindShown::Letter(_))),
            Piece::Meter | Piece::Route => !matches!(self.facts.role, HeadRole::Folder { .. }),
            Piece::Word => self.class != Class::Narrow && self.word().is_some(),
            Piece::Chips => self.kind == HeadKind::Part,
            Piece::Volume => self.height == 1 && self.class != Class::Narrow,
            Piece::Automation => self.facts.automation != AutoMode::Read || self.facts.curves != Curves::None,
            Piece::InputButton => self.kind == HeadKind::Part && self.class != Class::Narrow && self.facts.role == HeadRole::Strip,
            Piece::Sends => !self.facts.sends.is_empty(),
            Piece::Bake => self.facts.frozen.is_some(),
            Piece::Input => self.facts.input_label.is_some(),
        }
    }

    /// The columns that a piece takes on a line before the last of the left.
    fn width_of(&self, piece: Piece) -> i32 {
        match piece {
            Piece::Volume => len(&db_text(self.facts.volume)),
            Piece::Automation | Piece::Bake => 1,
            Piece::Chips => {
                let n = cast::column(self.chips().len());
                if n > 0 { n + self.chip_gap() * (n - 1) } else { 0 }
            }
            Piece::InputButton => 2,
            Piece::Badge => self.badge_width(),
            Piece::Word => self.word().map_or(0, |word| text_width(&word)),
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
    /// the right from the right edge, the last column blank. A piece of the
    /// right that draws nothing keeps its columns, and the last piece of
    /// the left can run over them.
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
        let mut free = edge;
        let first = self.hits.len();
        for piece in right.iter().rev() {
            let n = self.width_of(*piece);
            let used = self.piece(canvas, *piece, edge - n, y, n)?;
            if used > 0 {
                edge -= used + 1;
                free = edge;
            } else if n > 0 {
                edge -= n + 1;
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
                let own = self.hits.split_off(first);
                self.name_end = 0;
                self.draw(canvas, *piece, x, y, (free - x).max(1))?;
                let end = self.name_end;
                let of_name = self.hits.split_off(first);
                self.hits.extend(own.into_iter().filter(|hit| hit.rect.x >= end));
                self.hits.extend(of_name);
            }
        }
        Ok(())
    }

    /// `heads.compose` of the lines of the default head, or of the head
    /// of the master.
    fn render(&mut self, canvas: &mut Canvas) -> Result<(), Decline> {
        let (lines, mut y): (&[Piece], i32) = match self.kind {
            HeadKind::Part => {
                self.line(canvas, 0, &[Piece::Badge, Piece::Name], &[Piece::Volume, Piece::Bake, Piece::Automation, Piece::Chips])?;
                if self.height <= 1 {
                    return Ok(());
                }
                self.line(canvas, 1, &[Piece::InputButton, Piece::Word, Piece::Meter], &[])?;
                (&[Piece::Route, Piece::Sends, Piece::Input], 2)
            }
            HeadKind::Master => {
                self.line(canvas, 0, &[Piece::Name], &[Piece::Volume, Piece::Automation])?;
                (&[Piece::Meter, Piece::Route, Piece::Sends], 1)
            }
        };
        let indent = if self.class == Class::Narrow { 1 } else { 3 };
        for &piece in lines {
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
                let mut shown = w;
                self.name_end = x + text_width(&name);
                if let Some(KindShown::Absent(kind)) = &facts.kind {
                    let rest = w - text_width(&name) - 1;
                    if rest >= 4 {
                        canvas.text(area, x + w - rest, y, &fit(kind, rest, &look.ellipsis), "Dim");
                        shown = w - rest - 1;
                        self.name_end = x + w;
                    }
                }
                let style = if self.selected { "PartNameSel" } else { "PartName" };
                canvas.label(area.sub(x, y, shown, 1), &name, style, look);
                self.name_at = Some(x);
                w
            }
            Piece::Badge => {
                if let Some(KindShown::Letter(letter)) = &facts.kind {
                    let first: String = letter.chars().take(1).collect();
                    canvas.text(area, x + self.badge_width() - 1, y, &first, "PartIndex");
                }
                self.badge_width()
            }
            Piece::Volume => {
                let volume = db_text(facts.volume);
                if !self.shows(volume != DEFAULT_VOLUME) {
                    return Ok(0);
                }
                canvas.text(area, x, y, &volume, "PartInfo");
                len(&volume)
            }
            Piece::Automation => self.automation(canvas, x, y),
            Piece::Bake => {
                let letter = if facts.frozen == Some(Frozen::Held) { "f" } else { "F" };
                canvas.text(area, x, y, letter, "PartInfo");
                1
            }
            Piece::Chips => {
                let (list, gap) = (self.chips(), self.chip_gap());
                let mut drawn = false;
                for (i, flag) in list.iter().enumerate() {
                    let (on, some) = self.on(*flag);
                    let style = if on { flag.style() } else { "FlagOff" };
                    let cx = x + cast::column(i) * (1 + gap);
                    let letter = if some { flag.letter().to_lowercase() } else { flag.letter().to_owned() };
                    if self.shows(on) {
                        drawn = true;
                        canvas.text(area.sub(cx, y, 1, 1), 0, 0, &letter, style);
                    }
                    self.hit(cx, y, 1, (*flag).into());
                }
                let n = cast::column(list.len());
                if drawn { n + gap * (n - 1) } else { 0 }
            }
            Piece::InputButton => {
                let lit = facts.input == Inputs::Audio;
                if self.shows(lit) {
                    canvas.text(area.sub(x, y, 2, 1), 0, 0, &fit("in", 2, &look.ellipsis), if lit { "Input" } else { "PartIndex" });
                }
                self.hit(x, y, 2, Gesture::Input);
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
            Piece::Input => self.input_line(canvas, x, y, w),
            Piece::Word => {
                let word = self.word().unwrap_or_default();
                canvas.text(area, x, y, &word, "PartIndex");
                text_width(&word)
            }
        })
    }

    /// What the part takes in: the level at its audio input (a live
    /// part of the screen, [`super::overlay::InputLevel`], drawn here at
    /// rest), then the input, lit when the part hears it.
    fn input_line(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32) -> i32 {
        let (area, facts, look) = (self.area, self.facts, self.look);
        let right = x + w;
        let mut at = x;
        if facts.input == Inputs::Audio {
            canvas.text(area, at, y, &look.dot, "PartIndex");
            self.input = Some(Rect { x: at, y, w: 1, h: 1 });
            at += 2;
        }
        let heard = facts.input == Inputs::Audio && (facts.flags.monitor || facts.flags.armed);
        let label = fit(facts.input_label.as_deref().unwrap_or_default(), (right - at).max(1), &look.ellipsis);
        words(canvas, area, at, y, &label, if heard { "Input" } else { "PartInfo" }, look);
        w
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
    /// here: the view draws the meter over its place with the levels of
    /// now.
    fn meter(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32) -> i32 {
        let volume = db_text(self.facts.volume);
        let at = x + w - len(&volume);
        if at - 1 > x {
            let rail = self.area.sub(x, y, at - 1 - x, 1);
            for cell in 0..rail.w {
                canvas.text(rail, cell, 0, &self.look.meter_off, "MeterOff");
            }
            self.meter = Some(Rect { x, y, w: at - 1 - x, h: 1 });
            self.hit(x, y, at - x, Gesture::Volume);
        }
        if self.shows(volume != DEFAULT_VOLUME) {
            canvas.text(self.area, at, y, &volume, if self.selected { "Bright" } else { "PartInfo" });
        }
        self.hit(at, y, len(&volume), Gesture::Peak);
        w
    }

    /// The pan, then the devices that the sound goes through, and the
    /// part that it goes out to at the right. A VCA names the parts that
    /// it moves.
    fn route(&mut self, canvas: &mut Canvas, x: i32, y: i32, w: i32) -> i32 {
        let (area, facts, look) = (self.area, self.facts, self.look);
        if matches!(facts.role, HeadRole::Vca { .. }) {
            words(canvas, area, x, y, &fit(&facts.members, w, &look.ellipsis), "PartInfo", look);
            return w;
        }
        let right = x + w;
        let narrow = self.class == Class::Narrow;
        let pan = pan_text(facts.pan);
        let mut at = x;
        if !(narrow && pan == "C") {
            let knob = area.sub(at, y, len(&pan).max(3), 1);
            if self.shows(pan != "C") {
                canvas.text(knob, 0, 0, &fit(&pan, knob.w, &look.ellipsis), if pan == "C" { "PartIndex" } else { "PartInfo" });
            }
            self.hit(at, y, 4, Gesture::Pan);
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
    cast::column(text.len())
}


/// The cells of a head, the cells that a press reaches, and the place
/// of its meter, in the columns and lines of the head after its stripe.
#[derive(Debug)]
pub(crate) struct HeadCells {
    pub cells: Cells,
    pub hits: Vec<Hit>,
    pub meter: Option<Rect>,
    /// The cell of the level at the audio input of the part.
    pub input: Option<Rect>,
    /// The column where a mark on the part goes (`paw.view.set_marks`):
    /// the column of the name of the part, in the cells of the head.
    pub name_at: Option<i32>,
}

/// The cells of the head of a row, `width` columns wide (the stripe and
/// the head, without the rule) and `height` rows tall.
pub(crate) struct HeadPaint<'a> {
    pub facts: &'a HeadFacts,
    pub look: &'a Look,
    pub kind: HeadKind,
    pub width: u16,
    pub height: u16,
    pub selected: bool,
}

impl HeadPaint<'_> {
    /// Draw the cells as `paw.heads.draw` draws them: the ground of the
    /// headers, the frame with the stripe, the head, then the lit flags of
    /// the switches that the head did not show.
    ///
    /// # Errors
    ///
    /// The head shows what the painter cannot draw.
    pub(crate) fn cells(&self, styles: &dyn Fn(&str) -> Style) -> Result<HeadCells, Decline> {
        let mut cells = Cells::new(self.width, self.height);
        let mut canvas = Canvas { cells: &mut cells, styles };
        let (width, height) = (i32::from(self.width), i32::from(self.height));
        let row = Area::whole(Rect { x: 0, y: 0, w: width, h: height });
        canvas.fill(row, 0, 0, width, height, "PartHeader");
        canvas.fill(row, 0, 0, width, height, if self.selected { "PartHeaderSel" } else { "PartHeader" });
        let stripe = if self.selected { &self.look.stripe_sel } else { &self.look.stripe };
        for line in 0..height {
            canvas.text(row, 0, line, stripe, self.facts.hue.as_str());
        }
        let mut head = Head {
            facts: self.facts,
            look: self.look,
            area: row.sub(1, 0, width - 1, height),
            width: width - 1,
            height,
            class: Class::of(width - 1),
            kind: self.kind,
            selected: self.selected,
            shown: false,
            hits: Vec::new(),
            meter: None,
            input: None,
            name_at: None,
            name_end: 0,
        };
        head.render(&mut canvas)?;
        let lit: Vec<Flag> = Flag::ALL.into_iter().filter(|flag| flag.of(self.facts.flags) && !head.shown).collect();
        let at = head.width - 1 - cast::column(lit.len());
        for (i, flag) in lit.iter().enumerate() {
            canvas.text(head.area.sub(at + cast::column(i), 0, 1, 1), 0, 0, flag.letter(), flag.style());
        }
        Ok(HeadCells { cells, hits: head.hits, meter: head.meter, input: head.input, name_at: head.name_at })
    }
}
