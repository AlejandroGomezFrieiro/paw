//! One column of the mixer (`views/mixer_strip.tl`): the strip of a part,
//! a bus or the master. Top to bottom: the name on a plate in the color of
//! the part, where it plays into, its first devices and its sends when
//! there is room, a row that says what the column is, the meters beside
//! the fader, the peak, the volume, the pan and the switches.

use paw_scene::cells::{Rect, fit, text_width};
use serde::Serialize;

use super::rows::{Here, RowKind, RowMark};
use super::{Area, HitAction, Look, Pen, Surface, db_text, fader_position, round, row_of};
use crate::cast;
use crate::model::Id;

/// What a strip shows of its part.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Facts {
    pub id: Id,
    pub name: String,
    pub master: bool,
    pub bus: bool,
    /// The volume and the pan that play: the value of a lane at the
    /// playhead when a lane drives them, else the value of the part.
    pub volume: f64,
    pub pan: f64,
    /// A lane drives the volume: the strip marks the value with `A`.
    pub driven: bool,
    /// Each switch of the head in the order of its chips, and whether it is on.
    pub flags: Vec<(&'static str, bool)>,
    /// The name of the part that it plays into.
    pub output: Option<String>,
    /// The name of each device, and whether it is bypassed.
    pub devices: Vec<(String, bool)>,
    /// The name of the part of each send, and its level in dB.
    pub sends: Vec<(String, f64)>,
    /// How many sends of other parts feed a bus.
    pub sends_in: usize,
    /// The highlight groups of the plate of its name, without and with the
    /// cursor.
    pub plate: (String, String),
}

/// A column as the frame places it: the cursor on it, the row of the
/// cursor, the columns with the gap, the mark before the name, and the
/// first line of the strip.
pub(super) struct Column<'a> {
    pub facts: &'a Facts,
    pub selected: bool,
    pub here: Option<&'a Here>,
    pub width: i32,
    pub mark: Option<&'a str>,
    pub top: i32,
}

/// Where each piece of a drawn column is, in the lines and columns of the
/// body of the mixer (`Placed` of `views/mixer_strip.tl`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "MixerPlaced")]
pub(crate) struct Placed {
    pub x: i32,
    pub w: i32,
    pub id: Id,
    pub y: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sends: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact: Option<i32>,
    pub fader: i32,
    pub rows: i32,
    pub vol: i32,
    pub pan: i32,
    pub pan_w: i32,
    pub chips: i32,
    pub chip_gap: i32,
    pub flags: Vec<&'static str>,
}

/// The rows of a strip `height` tall that name its devices: none, or four.
fn device_rows(height: i32) -> i32 {
    if height >= 20 { 4 } else { 0 }
}

/// The rows above the fader of each strip of a mixer `height` tall: the
/// most that any kind of strip fills there.
pub(super) fn above_fader(height: i32) -> i32 {
    let at = |yes: bool| i32::from(yes);
    let plain = 1 + at(height >= 14) + device_rows(height) + at(height >= 12) + at((10..24).contains(&height)) + 2 * at(height >= 24);
    let vca = 1 + 3 * at(height >= 12) + 2 * at(height >= 24);
    plain.max(vca)
}

/// A device in a few cells: its name, after the mark of a bypass.
fn device_text(look: &Look, device: Option<&(String, bool)>) -> String {
    device.map_or_else(|| "?".to_owned(), |(name, bypass)| format!("{}{name}", if *bypass { look.bypass.as_str() } else { " " }))
}

/// A send in a few cells: `↗Rev -9`.
fn send_text(look: &Look, send: Option<&(String, f64)>) -> String {
    send.map_or_else(|| "?".to_owned(), |(name, level)| format!("{}{} {}", look.send, first_cells(name, SEND_NAME), number(level.round_ties_up())))
}

/// The cells that a send shows of the name of its bus.
const SEND_NAME: i32 = 3;

/// The first characters of `text` that fit in `cells` cells.
pub(super) fn first_cells(text: &str, cells: i32) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|ch| {
            used += text_width(ch.encode_utf8(&mut [0; 4]));
            used <= cells
        })
        .collect()
}

/// `value` as `%g` writes a whole number.
fn number(value: f64) -> String {
    if value == 0.0 { "0".to_owned() } else { format!("{value}") }
}

trait RoundUp {
    fn round_ties_up(self) -> f64;
}

impl RoundUp for f64 {
    /// To the nearest whole number, the halves up (`math.floor(x + 0.5)`).
    fn round_ties_up(self) -> f64 {
        (self + 0.5).floor()
    }
}

/// The words of the row under the name: `bus`, then how many devices,
/// sends (`↗1`) and sends in (`←2`) when no rows show them.
fn info_words(look: &Look, f: &Facts, devices_shown: bool, sends_shown: bool) -> String {
    let mut words = Vec::new();
    if f.bus {
        words.push("bus".to_owned());
    }
    if !f.devices.is_empty() && !devices_shown {
        words.push(f.devices.len().to_string());
    }
    if !f.sends.is_empty() && !sends_shown {
        words.push(format!("{}{}", look.send, f.sends.len()));
    }
    if f.bus && f.sends_in > 0 {
        words.push(format!("{}{}", look.send_in, f.sends_in));
    }
    words.join(" ")
}

/// A strip as it draws: the pen, the look, its column and its places.
struct Strip<'p, 'a, S: Surface> {
    pen: &'p mut Pen<'a, S>,
    look: &'p Look,
    c: &'p Column<'p>,
    body: Area,
    placed: Placed,
}

impl<S: Surface> Strip<'_, '_, S> {
    fn action(&self, kind: &'static str) -> HitAction {
        HitAction { kind, part: self.c.facts.id, index: None, flag: None }
    }

    fn hit(&mut self, x: i32, y: i32, w: i32, h: i32, action: HitAction) {
        self.pen.hit(self.body, Rect { x, y, w, h }, action);
    }

    /// The role `button`: `text` cut to the width in `style`.
    fn button(&mut self, x: i32, y: i32, w: i32, text: &str, style: &str, action: HitAction) {
        let area = self.body.sub(x, y, w, 1);
        let text = fit(text, area.w, &self.look.ellipsis);
        self.pen.canvas.text(area, 0, 0, &text, Some(style));
        self.hit(x, y, w, 1, action);
    }

    /// The rows where the strip names where it plays into, its devices,
    /// the VCAs it is under and its sends, from `y`. Gives the row after
    /// them.
    fn upper_rows(&mut self, height: i32, mut y: i32) -> i32 {
        let (look, c) = (self.look, self.c);
        let f = c.facts;
        let (x, w) = (self.placed.x, self.placed.w);
        if height >= 14 {
            self.placed.output = Some(y);
            if f.master {
                let text = fit(&format!("{} out", look.out), w - 1, &look.ellipsis);
                self.pen.canvas.text(self.body, x + 1, y, &text, Some("PartIndex"));
            } else {
                let text = format!("{} {}", look.out, f.output.as_deref().unwrap_or("Master"));
                self.button(x + 1, y, w - 1, &text, "PartInfo", self.action("output"));
            }
            y += 1;
        }
        if device_rows(height) > 0 {
            let slots = device_rows(height);
            (self.placed.devices, self.placed.slots) = (Some(y), Some(slots));
            let count = f.devices.len();
            for i in 1..=cast::count(slots) {
                let device = f.devices.get(i - 1);
                let insert = |index| HitAction { index: Some(index), ..self.action("insert") };
                if device.is_some() && i == 4 && count > i {
                    let at = c.here.filter(|here| here.kind == RowKind::Insert && here.index >= i).map(|here| here.index);
                    let text = at.map_or_else(|| format!("+{} more", count - i + 1), |at| device_text(look, f.devices.get(at - 1)));
                    self.button(x + 1, y, w - 1, &text, "PartInfo", insert(at.unwrap_or(i)));
                } else if let Some(device) = device {
                    let style = if device.1 { "PartIndex" } else { "PartInfo" };
                    self.button(x + 1, y, w - 1, &device_text(look, Some(device)), style, insert(i));
                } else {
                    let text = fit(if i == 1 { &look.dot } else { "" }, w - 1, &look.ellipsis);
                    self.pen.canvas.text(self.body, x + 1, y, &text, Some("PartIndex"));
                }
                y += 1;
            }
        }
        if !f.master && height >= 12 {
            y += 1;
        }
        if height >= 24 {
            self.placed.sends = Some(y);
            for i in 1..=2 {
                if let Some(send) = f.sends.get(i - 1) {
                    self.button(x + 1, y, w - 1, &send_text(look, Some(send)), "PartInfo", HitAction { index: Some(i), ..self.action("send") });
                }
                y += 1;
            }
        }
        y
    }

    /// The row that says what the column is, or names the insert or the
    /// send of the cursor when the strip has no rows for them.
    fn info_row(&mut self, full: i32, y: i32) {
        if full < 10 {
            return;
        }
        let (look, f, here) = (self.look, self.c.facts, self.c.here);
        let text = match here {
            Some(here) if here.kind == RowKind::Insert && self.placed.devices.is_none() => device_text(look, f.devices.get(here.index.wrapping_sub(1))),
            Some(here) if here.kind == RowKind::Send && self.placed.sends.is_none() => send_text(look, f.sends.get(here.index.wrapping_sub(1))),
            _ => info_words(look, f, self.placed.devices.is_some(), self.placed.sends.is_some()),
        };
        if text.is_empty() {
            return;
        }
        self.placed.compact = Some(y);
        let text = fit(&text, self.placed.w - 1, &look.ellipsis);
        self.pen.canvas.text(self.body, self.placed.x + 1, y, &text, Some("PartInfo"));
    }

    /// The fader, the volume, the pan and the switches, from line `y` of a
    /// strip `area` tall.
    fn lower_rows(&mut self, area: i32, mut y: i32) {
        let (look, c) = (self.look, self.c);
        let f = c.facts;
        let (x, w) = (self.placed.x, self.placed.w);
        let rows = (area - y - 4).max(1);
        (self.placed.fader, self.placed.rows) = (y, rows);
        self.hit(x, y, w, rows, self.action("fader"));
        self.fader(self.body.sub(x + w / 2, y, 3, rows), fader_position(f.volume), c.selected);
        y += rows;
        let vol = if f.driven { format!("{} A", db_text(f.volume)) } else { db_text(f.volume) };
        self.hit(x, y + 1, w, 1, self.action("volume"));
        let label = self.body.sub(x + w - text_width(&vol), y + 1, text_width(&vol), 1);
        let text = fit(&vol, label.w, &look.ellipsis);
        self.pen.canvas.text(label, 0, 0, &text, Some(if c.selected { "Bright" } else { "PartInfo" }));
        let pan_w = 7.min(w - 1);
        self.pan(self.body.sub(x + 1, y + 2, pan_w, 1), f.pan);
        self.hit(x + 1, y + 2, pan_w, 1, self.action("pan"));
        (self.placed.vol, self.placed.pan, self.placed.pan_w, self.placed.chips) = (y + 1, y + 2, pan_w, y + 3);
        let gap = i32::from(w >= 8);
        self.placed.chip_gap = gap;
        for (i, (flag, on)) in (0..).zip(&f.flags) {
            let (letter, style) = switch(flag);
            let at = x + 1 + i * (1 + gap);
            let area = self.body.sub(at, y + 3, 1, 1);
            self.pen.canvas.text(area, 0, 0, letter, Some(if *on { style } else { "FlagOff" }));
            self.hit(at, y + 3, 1, 1, HitAction { flag: Some(flag), ..self.action("flag") });
            self.placed.flags.push(flag);
        }
        if f.master {
            self.pen.canvas.text(self.body, x + 1, y + 3, "master", Some("PartIndex"));
        }
    }

    /// The role `fader` on `area`: the rail, 0 dB on it, and the cap at
    /// `at`.
    fn fader(&mut self, area: Area, at: f64, selected: bool) {
        let (look, rows, mid) = (self.look, area.h, area.w / 2);
        self.pen.canvas.paint(area, Rect { x: mid, y: 0, w: 1, h: rows }, Some(look.fader_rail), "FaderPart");
        self.pen.canvas.text(area, mid, rows - 1 - row_of(fader_position(0.0), rows), &look.zero, Some("FaderZero"));
        let cap = look.fader.repeat(cast::count(area.w));
        self.pen.canvas.text(area, 0, rows - 1 - row_of(at, rows), &cap, Some(if selected { "FaderSel" } else { "Fader" }));
    }

    /// The role `knob` on `area` (`paw.draw.pan`): a rail with a mark
    /// where the pan sits.
    fn pan(&mut self, area: Area, pan: f64) {
        let look = self.look;
        let at = round((pan.clamp(-1.0, 1.0) + 1.0) / 2.0 * f64::from(area.w - 1));
        let rail = look.pan_rail.repeat(cast::count(area.w));
        self.pen.canvas.text(area, 0, 0, &rail, Some("FaderPart"));
        self.pen.canvas.text(area, at, 0, &look.pan_mark, Some(if pan.abs() < 0.005 { "PartInfo" } else { "Bright" }));
    }
}

/// The letter of a switch and its highlight group when it is on.
fn switch(flag: &str) -> (&'static str, &'static str) {
    match flag {
        "mute" => ("M", "Mute"),
        "solo" => ("S", "Solo"),
        "armed" => ("R", "Armed"),
        _ => ("I", "Monitor"),
    }
}

/// Draw the column `c` at `x` of the body `root` of a mixer, from line
/// `c.top`. Gives where its pieces are, in the lines of the strip.
pub(super) fn draw<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, root: Area, x: i32, c: &Column<'_>) -> Placed {
    let w = c.width - 1;
    let full = root.h;
    let area = full - c.top;
    let body = root.sub(0, c.top, root.w, area);
    pen.canvas.paint(body, Rect { x, y: 0, w, h: area }, Some(' '), if c.selected { "PartHeaderSel" } else { "PartHeader" });
    let placed = Placed { x, w, id: c.facts.id, ..Placed::default() };
    let mut strip = Strip { pen, look, c, body, placed };
    strip.hit(x, 0, w, area, strip.action("strip"));
    let chip = body.sub(x, 0, w, 1);
    let plate = if c.selected { &c.facts.plate.1 } else { &c.facts.plate.0 };
    strip.pen.canvas.paint(chip, Rect { x: 0, y: 0, w: chip.w, h: chip.h }, Some(' '), plate);
    let name = fit(&format!("{}{}", c.mark.unwrap_or(""), c.facts.name), chip.w - 1, &look.ellipsis);
    strip.pen.canvas.text(chip, 1, 0, &name, None);
    let y = strip.upper_rows(full, 1);
    strip.info_row(full, y);
    strip.lower_rows(area, above_fader(full));
    strip.placed
}

/// The places of `p` in the lines of the body of the mixer: `top` lines
/// down, with `y` at the fader.
pub(super) fn moved(mut p: Placed, top: i32) -> Placed {
    for at in [&mut p.output, &mut p.devices, &mut p.sends, &mut p.compact] {
        *at = at.map(|line| line + top);
    }
    for at in [&mut p.fader, &mut p.vol, &mut p.pan, &mut p.chips] {
        *at += top;
    }
    p.y = p.fader;
    p
}

/// Mark the row of the strip `p` that the cursor is on, in the groups of
/// `groups`: a mark at the left edge of the strip beside the row, or the
/// switch lit.
pub(super) fn mark_row<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, body: Area, p: &Placed, row: &Here, groups: &RowMark) {
    let line = match row.kind {
        RowKind::Insert if p.devices.is_some() => p.devices.zip(p.slots).map(|(at, slots)| at + i32::try_from(row.index).unwrap_or(0).min(slots) - 1),
        RowKind::Send if p.sends.is_some() && row.index <= 2 => p.sends.map(|at| at + i32::try_from(row.index).unwrap_or(0) - 1),
        RowKind::Insert | RowKind::Send => p.compact,
        RowKind::Volume => Some(p.vol),
        RowKind::Pan => Some(p.pan),
        RowKind::Toggle => None,
    };
    if let Some(y) = line {
        pen.canvas.paint(body, Rect { x: p.x + 1, y, w: p.w - 1, h: 1 }, None, &groups.line);
        pen.canvas.text(body, p.x, y, &look.mark, Some(groups.mark.as_str()));
        return;
    }
    if row.kind == RowKind::Toggle {
        for (i, flag) in (0..).zip(&p.flags) {
            if Some(*flag) == row.field.as_deref() {
                pen.canvas.paint(body, Rect { x: p.x + 1 + i * (1 + p.chip_gap), y: p.chips, w: 1, h: 1 }, None, &groups.switch);
            }
        }
    }
}
