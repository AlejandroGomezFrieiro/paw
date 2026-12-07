//! The painter of the rows of the arrange view (ADR 0140): Rust draws the
//! head of the row of a part from the description that Lua gives once
//! (`paw.view.define`) and the model, and keeps the cells of each row
//! that it drew while what the row shows stays the same.
//!
//! The painter draws what the default head of the Lua runtime draws, cell
//! for cell. It declines a row that shows something that it cannot draw
//! yet: then Lua draws the row.

mod head;
#[cfg(test)]
mod tests;

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use paw_scene::cells::{Cells, Style};
use paw_scene::description::ViewDescription;
use thiserror::Error;

use crate::model::Id;
use crate::model::graph::Role;
use crate::session::Session;

pub(crate) use head::{Curves, Flags, HeadFacts, HeadPaint, Inputs};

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
    #[error("a part that sounds")]
    Sounds,
    #[error("a meter that holds a peak")]
    HeldPeak,
    #[error("the first row of a closed fold")]
    Fold,
    #[error("a head that names its input")]
    InputLine,
    #[error("a color whose highlight group is not set")]
    NoHue,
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
    pub hues: Vec<String>,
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
            hues: description.hues.clone(),
        })
    }

    /// The color of a part with the color `own` at place `index` (from
    /// 1) of the part list, as `paw.draw.colour_of` gives it.
    fn colour<'a>(&'a self, own: Option<&'a str>, index: usize) -> &'a str {
        match own.filter(|colour| is_colour(colour)) {
            Some(colour) => colour,
            None => &self.hues[index.saturating_sub(1) % self.hues.len()],
        }
    }
}

/// Whether `text` is a color as `#rrggbb`.
fn is_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The name of the highlight group of the color `colour` itself (`fg` of
/// `paw.draw.hue`).
fn hue_fg(colour: &str) -> String {
    format!("Hue_fg_{}", &colour[1..])
}

/// A row of a part that a window shows: the part, its lines, whether the
/// cursor is on it, and whether it stands for a closed fold of parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeadRow {
    pub part: Id,
    pub height: u16,
    pub selected: bool,
    pub fold: bool,
}

/// What the painter reads besides the row: the model, the look and its
/// revision, the color mode, and the styles of the highlight groups by
/// name.
pub(crate) struct Sources<'a> {
    pub session: &'a Session,
    pub look: &'a Look,
    pub look_revision: u64,
    /// The colors of the theme in 24 bits, whatever the terminal shows.
    pub full_colour: bool,
    pub styles: &'a dyn Fn(&str) -> Style,
    /// Whether a highlight group is set.
    pub known: &'a dyn Fn(&str) -> bool,
}

/// Where a row is kept: a part at one size, with or without the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Place {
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
    kept: HashMap<Place, (Stamp, Cells)>,
    /// The parts whose meter holds a peak that Lua draws.
    held: HashSet<Id>,
    /// How many rows it drew, and did not take from the kept rows.
    pub drawn: u64,
}

impl RowPainter {
    /// Forget each kept row: a highlight group changed.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
    }

    /// Whether the meter of `part` holds a peak, which Lua keeps and
    /// draws: the painter does not draw the row of such a part.
    pub(crate) fn hold(&mut self, part: Id, held: bool) {
        if held {
            self.held.insert(part);
        } else {
            self.held.remove(&part);
        }
    }

    /// The cells of the head of `row`, `width` columns wide: the kept
    /// cells when what the row shows is the same, else new cells.
    ///
    /// # Errors
    ///
    /// The row shows what the painter cannot draw.
    pub(crate) fn head(&mut self, row: HeadRow, width: u16, sources: &Sources) -> Result<&Cells, Decline> {
        let session = sources.session;
        let project = &session.doc.project;
        let part = project.part(row.part).ok_or(Decline::NoPart)?;
        let (left, right) = session.meter(row.part);
        if left.max(right) > 1e-5 {
            return Err(Decline::Sounds);
        }
        if self.held.contains(&row.part) {
            return Err(Decline::HeldPeak);
        }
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
        let place = Place { part: row.part, width, height: row.height, selected: row.selected };
        if self.kept.len() >= KEEP && !self.kept.contains_key(&place) {
            self.kept.clear();
        }
        match self.kept.entry(place) {
            Entry::Occupied(kept) if kept.get().0 == stamp => Ok(&kept.into_mut().1),
            entry => {
                let facts = facts(session, part, index, sources)?;
                let paint = HeadPaint { facts: &facts, look: sources.look, width, height: row.height, selected: row.selected };
                let cells = paint.cells(sources.styles)?;
                self.drawn += 1;
                Ok(&entry.insert_entry((stamp, cells)).into_mut().1)
            }
        }
    }
}

/// What the head of `part` shows, at place `index` of the part list.
///
/// # Errors
///
/// The part is one that the painter cannot draw.
fn facts(session: &Session, part: &crate::model::Part, index: usize, sources: &Sources) -> Result<HeadFacts, Decline> {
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
    let hue = hue_fg(colour);
    if !(sources.known)(&hue) {
        return Err(Decline::NoHue);
    }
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
