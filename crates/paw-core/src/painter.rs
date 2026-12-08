//! The painter of the rows of the arrange view (ADR 0140): Rust draws the
//! head and the timeline of the row of a part from the description that
//! Lua gives once (`paw.view.define`) and the model, and keeps the cells
//! of each row that it drew while what the row shows stays the same.
//!
//! The painter draws what the default head and the timeline of the Lua
//! runtime draw, cell for cell. It declines a window that shows something
//! that it cannot draw yet: then Lua draws the whole window.

mod body;
mod canvas;
mod clip;
mod clip_lanes;
mod head;
mod hue;
mod overlay;
mod rows;
#[cfg(test)]
mod tests;
mod time;
mod wave;
mod window;

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use paw_scene::cells::Style;
use paw_scene::description::{ViewDescription, WaveScale};
use thiserror::Error;

use crate::model::Id;
use crate::model::graph::Role;
use crate::session::Session;
use crate::view_state::WindowId;

pub(crate) use body::{BodyCells, BodyRow, Member, Timeline};
pub(crate) use hue::{HuePalette, Hues, groups as hue_groups};
pub(crate) use overlay::{Crossed, Fill, Levels, LiveOverlay, Meter, MeterGlyphs, MeterHolds, Playhead, stereo_group};
pub(crate) use head::{Curves, Flags, Gesture, HeadCells, HeadFacts, HeadKind, HeadPaint, Inputs};
pub(crate) use rows::CurveGlyphs;
pub(crate) use time::TimeAxis;
pub(crate) use window::{PaintedRow, PlacedRow, WindowFacts, WindowPaint, window_decline};

/// Why the painter does not draw a row: Lua draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub(crate) enum Decline {
    #[error("the view gives no glyphs and no hues")]
    NoLook,
    #[error("no such part")]
    NoPart,
    #[error("the master")]
    Master,
    #[error("a part that is not a strip")]
    NotStrip,
    #[error("a part in a group")]
    InGroup,
    #[error("a part of a kind")]
    Kind,
    #[error("a frozen part")]
    Frozen,
    #[error("the return row of a subproject")]
    Return,
    #[error("the first row of a closed fold")]
    Fold,
    #[error("a head that names its input")]
    InputLine,
    #[error("a color whose highlight group is not set")]
    NoHue,
    #[error("a group of parts")]
    Group,
    #[error("a window with time folds or folded blocks")]
    Folds,
    #[error("a window of a subproject")]
    Nested,
    #[error("a layer of an extension over the clips")]
    Layers,
    #[error("a part that a subproject shows in place")]
    InPlace,
    #[error("a take being made")]
    Recording,
    #[error("the volume curve of the cursor's part")]
    Curve,
    #[error("a clip of a kind that the painter does not draw")]
    ClipKind,
    #[error("a clip with modifiers")]
    Modifiers,
    #[error("a clip that is stretched or shifted in pitch")]
    Stretched,
    #[error("a waveform in pixels")]
    Pixels,
    #[error("a clip whose sound is being made again")]
    Stretching,
    #[error("a clip lane that a producer writes")]
    Derived,
    #[error("a take of sound on a take lane")]
    TakeSound,
    #[error("a head of an extension or of the user")]
    Head,
    #[error("the volume curve of the master")]
    MasterCurve,
    #[error("a lane of a parameter, a macro, states or the mute of a send")]
    LaneTarget,
}

/// The glyphs and the colors of the description of the arrange view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub stripe: String,
    pub stripe_sel: String,
    pub meter_off: String,
    pub chain: String,
    pub out: String,
    pub send: String,
    pub ellipsis: String,
    pub bar: String,
    pub beat: String,
    pub scope_end: String,
    pub clip_start: String,
    pub step: String,
    pub tick: String,
    pub muted: String,
    pub link: String,
    pub full: String,
    pub upper: String,
    pub lower: String,
    pub peak: String,
    /// The marks of a clip lane of notes and of sound, of a lane that
    /// feeds no strip, and of the take that plays.
    pub notes: String,
    pub wave: String,
    pub silent: String,
    pub play: String,
    pub meter_full: char,
    pub meter_half: char,
    pub playhead: char,
    pub cap: char,
    /// The eight blocks from the lowest.
    pub eighths: Vec<String>,
    pub hues: Vec<String>,
    pub ascii: bool,
    pub wave_scale: WaveScale,
}

impl Look {
    /// The look that `description` gives.
    ///
    /// # Errors
    ///
    /// The description has no hues, or lacks a glyph.
    pub(crate) fn of(description: &ViewDescription) -> Result<Self, Decline> {
        let glyph = |name: &str| description.glyphs.get(name).cloned().ok_or(Decline::NoLook);
        if description.hues.is_empty() {
            return Err(Decline::NoLook);
        }
        Ok(Look {
            stripe: glyph("stripe")?,
            stripe_sel: glyph("stripe_sel")?,
            meter_off: glyph("meter_off")?,
            chain: glyph("chain")?,
            out: glyph("out")?,
            send: glyph("send")?,
            ellipsis: glyph("ellipsis")?,
            bar: glyph("bar")?,
            beat: glyph("beat")?,
            scope_end: glyph("scope_end")?,
            clip_start: glyph("clip_start")?,
            step: glyph("step")?,
            tick: glyph("tick")?,
            muted: glyph("muted")?,
            link: glyph("link")?,
            full: glyph("full")?,
            upper: glyph("upper")?,
            lower: glyph("lower")?,
            peak: glyph("peak")?,
            notes: glyph("notes")?,
            wave: glyph("wave")?,
            silent: glyph("silent")?,
            play: glyph("play")?,
            meter_full: one(&glyph("meter_full")?)?,
            meter_half: one(&glyph("meter_half")?)?,
            playhead: one(&glyph("playhead")?)?,
            cap: one(&glyph("cap")?)?,
            eighths: eighths(&glyph("eighths")?)?,
            hues: description.hues.clone(),
            ascii: description.ascii,
            wave_scale: description.wave_scale,
        })
    }

    /// The color of a part in no group with the color `own` at place
    /// `index` (from 1) of the part list.
    fn colour<'a>(&'a self, own: Option<&'a str>, index: usize) -> &'a str {
        colour_by_place(own, index, &self.hues).expect("a look has hues: `Look::of` refuses a view without them")
    }

    /// The block of `n` eighths of a cell, from 1 to 8.
    fn eighth(&self, n: i32) -> &str {
        usize::try_from(n - 1).ok().and_then(|i| self.eighths.get(i)).map_or(" ", String::as_str)
    }

}

/// The one character of `text`.
fn one(text: &str) -> Result<char, Decline> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(glyph), None) => Ok(glyph),
        _ => Err(Decline::NoLook),
    }
}

/// The eight blocks of `text`, one character each.
fn eighths(text: &str) -> Result<Vec<String>, Decline> {
    let blocks: Vec<String> = text.chars().map(String::from).collect();
    if blocks.len() == 8 { Ok(blocks) } else { Err(Decline::NoLook) }
}

/// The color of a part in no group, with the color `own`, at place
/// `index` (from 1) of the part list, as `paw.draw.colour_of` gives it:
/// its own color, else the hue of its place. None when `hues` is empty.
pub(crate) fn colour_by_place<'a>(own: Option<&'a str>, index: usize, hues: &'a [String]) -> Option<&'a str> {
    own.filter(|colour| is_colour(colour)).or_else(|| hues.get(index.saturating_sub(1) % hues.len().max(1)).map(String::as_str))
}

/// Whether `text` is a color as `#rrggbb`.
pub(crate) fn is_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The name of the highlight group `name` of the shades of the color
/// `colour` (`paw.draw.hue`): `fg` is the color itself.
fn hue(name: &str, colour: &str) -> String {
    format!("Hue_{name}_{}", &colour[1..])
}

/// A row of a part that a window shows: the window, the part, its lines,
/// whether the cursor is on it, and whether it stands for a closed fold of
/// parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeadRow {
    pub window: WindowId,
    pub part: Id,
    pub height: u16,
    pub selected: bool,
    pub fold: bool,
}

/// What the painter reads besides the row and the model: the look and its
/// revision, the color of the master, the color mode, and the styles of
/// the highlight groups by name.
pub(crate) struct Sources<'a> {
    pub look: &'a Look,
    pub look_revision: u64,
    /// The color of the master in the theme (`#rrggbb`).
    pub master_colour: &'a str,
    /// The colors of the theme in 24 bits, whatever the terminal shows.
    pub full_colour: bool,
    pub styles: &'a dyn Fn(&str) -> Style,
    /// Whether a highlight group is set.
    pub known: &'a dyn Fn(&str) -> bool,
}

/// Where a row is kept: a part in a window at one size, with or without
/// the cursor. Two windows keep their own rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Place {
    window: WindowId,
    part: Id,
    width: u16,
    height: u16,
    selected: bool,
}

/// What the cells of a row were drawn from: while it is the same, the
/// cells are the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    part: u64,
    song: u64,
    index: usize,
    look: u64,
    full_colour: bool,
}

/// The rows that the painter keeps before it forgets them all: more than
/// the rows of many windows at two sizes.
const KEEP: usize = 1024;

/// The painter of the heads of the rows of the arrange view, with the
/// cells of each row that it drew.
#[derive(Default)]
pub(crate) struct RowPainter {
    kept: HashMap<Place, (Stamp, Rc<HeadCells>)>,
    bodies: HashMap<Place, (body::Stamp, Rc<BodyCells>)>,
    /// How many heads it drew, and did not take from the kept rows.
    pub drawn: u64,
    /// How many timelines of rows it drew, and did not take from the kept
    /// rows.
    pub bodies_drawn: u64,
}

impl RowPainter {
    /// Forget each kept row: a highlight group changed.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
        self.bodies.clear();
    }

    /// The cells of the head of `row`, `width` columns wide: the kept
    /// cells when what the row shows is the same, else new cells.
    ///
    /// # Errors
    ///
    /// The row shows what the painter cannot draw.
    pub(crate) fn head(&mut self, row: HeadRow, width: u16, session: &Session, sources: &Sources) -> Result<Rc<HeadCells>, Decline> {
        let project = &session.doc.project;
        let part = project.part(row.part).ok_or(Decline::NoPart)?;
        if row.fold {
            return Err(Decline::Fold);
        }
        let index = project.parts.iter().position(|p| p.id() == row.part).map_or(0, |i| i + 1);
        let revisions = &session.doc.revisions;
        let stamp = Stamp {
            part: revisions.of(row.part),
            song: revisions.song(),
            index,
            look: sources.look_revision,
            full_colour: sources.full_colour,
        };
        let place = Place { window: row.window, part: row.part, width, height: row.height, selected: row.selected };
        if self.kept.len() >= KEEP && !self.kept.contains_key(&place) {
            self.kept.clear();
        }
        match self.kept.entry(place) {
            Entry::Occupied(kept) if kept.get().0 == stamp => Ok(Rc::clone(&kept.get().1)),
            entry => {
                let (facts, kind) = if row.part == project.master.id() {
                    (master_facts(session, part, sources)?, HeadKind::Master)
                } else {
                    (facts(session, part, index, sources)?, HeadKind::Part)
                };
                let paint = HeadPaint { facts: &facts, look: sources.look, kind, width, height: row.height, selected: row.selected };
                let cells = Rc::new(paint.cells(sources.styles)?);
                self.drawn += 1;
                entry.insert_entry((stamp, Rc::clone(&cells)));
                Ok(cells)
            }
        }
    }
}

/// The color of `part` at place `index` of the part list, when the
/// painter draws its row.
///
/// # Errors
///
/// The part is one that the painter cannot draw.
fn colour_of<'a>(session: &Session, part: &'a crate::model::Part, index: usize, sources: &'a Sources) -> Result<&'a str, Decline> {
    let project = &session.doc.project;
    let id = part.id();
    if id == project.master.id() {
        return Err(Decline::Master);
    }
    if part.role() != Some(Role::Strip) {
        return Err(Decline::NotStrip);
    }
    if part.parent.is_some() {
        return Err(Decline::InGroup);
    }
    if part.kind.is_some() {
        return Err(Decline::Kind);
    }
    if session.freeze_played(id).is_some() {
        return Err(Decline::Frozen);
    }
    if session.nest_returned(id).ok().flatten().is_some() {
        return Err(Decline::Return);
    }
    let colour = sources.look.colour(part.color.as_deref(), index);
    if !(sources.known)(&hue("fg", colour)) {
        return Err(Decline::NoHue);
    }
    Ok(colour)
}

/// The colors that the rows of `parts` and the head of the master draw
/// with, in the order of `parts`, the master's last: each a color that
/// needs the groups of its shades.
pub(crate) fn row_colours<'a>(session: &'a Session, look: &'a Look, parts: &'a [Id], master_colour: &'a str) -> impl Iterator<Item = &'a str> {
    let project = &session.doc.project;
    let master = project.master.color.as_deref().filter(|colour| is_colour(colour)).unwrap_or(master_colour);
    parts
        .iter()
        .filter_map(move |id| {
            let index = project.parts.iter().position(|p| p.id() == *id)?;
            Some(look.colour(project.parts[index].color.as_deref(), index + 1))
        })
        .chain(std::iter::once(master))
}

/// What the head of the master shows.
///
/// # Errors
///
/// The color of the master has no highlight group yet.
fn master_facts(session: &Session, master: &crate::model::Part, sources: &Sources) -> Result<HeadFacts, Decline> {
    let colour = master.color.as_deref().filter(|colour| is_colour(colour)).unwrap_or(sources.master_colour);
    if !is_colour(colour) || !(sources.known)(&hue("fg", colour)) {
        return Err(Decline::NoHue);
    }
    head_facts(session, master, hue("fg", colour))
}

/// What the head of `part` shows, at place `index` of the part list.
///
/// # Errors
///
/// The part is one that the painter cannot draw.
fn facts(session: &Session, part: &crate::model::Part, index: usize, sources: &Sources) -> Result<HeadFacts, Decline> {
    let hue = hue("fg", colour_of(session, part, index, sources)?);
    head_facts(session, part, hue)
}

/// What the head of `part`, in the color of the highlight group `hue`,
/// shows.
fn head_facts(session: &Session, part: &crate::model::Part, hue: String) -> Result<HeadFacts, Decline> {
    let project = &session.doc.project;
    let id = part.id();
    let name_of = |to: Id| project.part(to).map(|t| t.name.clone());
    let lanes: Vec<_> = part.curve_lanes().collect();
    Ok(HeadFacts {
        name: part.name.clone(),
        volume: part.volume(),
        pan: part.pan(),
        flags: Flags { mute: part.is_muted(), solo: part.solo(), armed: part.armed(), monitor: part.monitor() },
        input: match (part.input().is_some(), part.midi_input().is_some()) {
            (true, _) => Inputs::Audio,
            (false, true) => Inputs::Midi,
            (false, false) => Inputs::None,
        },
        automation: part.automation(),
        curves: if lanes.iter().any(|lane| lane.enabled && !lane.points.is_empty()) {
            Curves::Playing
        } else if lanes.is_empty() {
            Curves::None
        } else {
            Curves::Still
        },
        output: project.output(id).filter(|to| *to != project.master.id()).and_then(name_of),
        sends: project.sends(id).iter().filter_map(|send| Some((name_of(send.target)?, send.level))).collect(),
        devices: part.devices().iter().map(|device| session.device_shown_name(device).to_string()).collect(),
        hue,
    })
}
