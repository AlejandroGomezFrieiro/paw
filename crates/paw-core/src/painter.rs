//! The painter of the rows of the arrange view (ADR 0140): Rust draws the
//! head and the timeline of the row of a part from the description that
//! Lua gives once (`paw.view.define`) and the model, and keeps the cells
//! of each row that it drew while what the row shows stays the same.
//!
//! The painter draws what the default head and the timeline of the Lua
//! runtime draw, cell for cell. It declines a window that shows something
//! that it cannot draw yet: then Lua draws the whole window.

mod body;
pub(crate) mod canvas;
mod clip;
mod clip_lanes;
mod folds;
mod group;
mod head;
mod hue;
mod lua_heads;
mod marks;
mod names;
mod nest;
mod overlay;
mod roll;
mod rows;
mod ruler;
#[cfg(test)]
mod tests;
mod time;
mod wave;
mod wave_view;
mod window;

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use paw_scene::cells::Style;
use paw_scene::description::{ViewDescription, WaveScale};
use rustc_hash::FxHasher;
use thiserror::Error;

use crate::model::{Id, Part, Project};
use crate::model::graph::{Role, Routes};
use crate::session::Session;
use crate::closing::Closing;
use crate::view_state::{SeatId, WindowId, group_of};

pub(crate) use body::{BodyCells, BodyRow, Member, Timeline};
pub(crate) use folds::{FoldCursor, FoldPaint, FoldTarget};
pub(crate) use marks::MarksPlace;
pub(crate) use hue::{HuePalette, Hues, groups as hue_groups, shade_group};
pub(crate) use lua_heads::{LuaDrawn, LuaHeadAsk, LuaHeads, LuaRow};
pub(crate) use overlay::{Crossed, Fill, InputLevel, Levels, LiveOverlay, Meter, MeterGlyphs, MeterHolds, Playhead, meter_style, recording_style, stereo_group};
pub(crate) use names::shown_names;
pub(crate) use nest::Places;
pub(crate) use head::{Curves, Flags, HeadRole, Share, Gesture, Frozen, HeadCells, HeadFacts, HeadKind, HeadPaint, Inputs};
pub(crate) use roll::{BehindNote, ControlMove, Controller, CurveCursor, GridShows, LaneAlong, LaneBody, LaneHere, LaneNote, LegendEntry, Notice, PitchLine, RollLaneCells, PlacedNote, RollGrid, RollKeys, RollLook, RollPainter, Spot, draw_note, legend_cells, stamp as roll_stamp};
pub(crate) use rows::CurveGlyphs;
pub(crate) use ruler::{Clock, Composition, Placed, RulerAsk, RulerMark, RulerOp};
pub(crate) use time::TimeAxis;
pub(crate) use wave_view::{Body as WaveBody, Over as WaveOver, Run as WaveRun, SliceMark, Sound as WaveSound, WaveLook, WaveShape, fade_cells, runs as wave_runs, slice_cells};
pub(crate) use window::{Line, PaintedRow, PlacedRow, WindowFacts, WindowPaint, window_decline};

/// Why the painter does not draw a row: Lua draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub(crate) enum Decline {
    #[error("the view gives no glyphs and no hues")]
    NoLook,
    #[error("no such part")]
    NoPart,
    #[error("the master")]
    Master,
    #[error("a part whose head is not a strip, a bus or a VCA")]
    OtherHead,
    #[error("a color whose highlight group is not set")]
    NoHue,
    #[error("a part column without its folds")]
    BareNames,
    #[error("a clip of a take or source lane across a time fold")]
    FoldedLane,
    #[error("a layer of an extension over the clips")]
    Layers,
    #[error("a take being made")]
    Recording,
    #[error("a clip of a kind that the painter does not draw")]
    ClipKind,
    #[error("a modifier of a kind of an extension on a clip, or a modifier on a clip lane")]
    Modifiers,
    #[error("a clip whose sound is being made again")]
    Stretching,
    #[error("a clip lane that a producer writes")]
    Derived,
    #[error("a head that Lua draws, whose cells for the state or the size of its row are not kept")]
    Head,
    #[error("a head of an extension or of the user that shows pixels")]
    HeadPicture,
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
    /// The line of an overview of clips, and the mark of the sends that a
    /// bus takes.
    pub overview: String,
    pub send_in: String,
    /// The mark of a subproject, the mark of its places, the edges of its
    /// blocks down a row in place, the closing line under its parts, and
    /// the frame of a block.
    pub nest: String,
    pub places: String,
    pub nest_guide: char,
    pub nest_close: char,
    pub frame: FrameGlyphs,
    /// The mark of a closed fold, and the dot between the words of its
    /// top edge.
    pub closed: String,
    pub dot: String,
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
            overview: glyph("overview")?,
            send_in: glyph("send_in")?,
            nest: glyph("nest")?,
            places: glyph("places")?,
            nest_guide: one(&glyph("nest_guide")?)?,
            nest_close: one(&glyph("nest_close")?)?,
            frame: FrameGlyphs {
                top_left: glyph("tl")?,
                top_right: glyph("tr")?,
                bottom_left: glyph("bl")?,
                bottom_right: glyph("br")?,
                across: glyph("h")?,
                down: glyph("v")?,
            },
            closed: glyph("closed")?,
            dot: glyph("dot")?,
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

    /// The color of `part` ([`part_colour`]), with no color of the master.
    fn colour<'a>(&'a self, project: &'a Project, part: &'a Part) -> &'a str {
        part_colour(project, part, &self.hues, None).expect("a look has hues: `Look::of` refuses a view without them")
    }

    /// The block of `n` eighths of a cell, from 1 to 8.
    fn eighth(&self, n: i32) -> &str {
        usize::try_from(n - 1).ok().and_then(|i| self.eighths.get(i)).map_or(" ", String::as_str)
    }

}

/// The corners and the lines of a frame of cells.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FrameGlyphs {
    pub top_left: String,
    pub top_right: String,
    pub bottom_left: String,
    pub bottom_right: String,
    pub across: String,
    pub down: String,
}

/// The one character of `text`.
fn one(text: &str) -> Result<char, Decline> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(glyph), None) => Ok(glyph),
        _ => Err(Decline::NoLook),
    }
}

/// The eight blocks of `text`, one character each: one for each eighth
/// of a cell.
pub(super) fn eighths(text: &str) -> Result<Vec<String>, Decline> {
    let blocks: Vec<String> = text.chars().map(String::from).collect();
    if blocks.len() == 8 { Ok(blocks) } else { Err(Decline::NoLook) }
}

/// The color of a part in no group, with the color `own`, at place
/// `index` (from 1) of the part list, as `paw.draw.colour_of` gives it:
/// its own color, else the hue of its place. None when `hues` is empty.
pub(crate) fn colour_by_place<'a>(own: Option<&'a str>, index: usize, hues: &'a [String]) -> Option<&'a str> {
    own.filter(|colour| is_colour(colour)).or_else(|| hues.get(index.saturating_sub(1) % hues.len().max(1)).map(String::as_str))
}

/// How deep groups go inside groups at most, as the row map reads them.
const GROUP_DEPTH: usize = 64;

/// The color of `part`, the one rule of the colors of parts
/// (`paw.draw.colour_of` asks it): its own color, else `master` for the
/// master, else the color of its group (and so on up the groups), else
/// the hue of the place in the part list of the last part that it looked
/// at, from `hues` in turn. None when `hues` is empty and no color is
/// found before.
pub(crate) fn part_colour<'a>(project: &'a Project, part: &'a Part, hues: &'a [String], master: Option<&'a str>) -> Option<&'a str> {
    let mut last = part;
    let groups = std::iter::successors(Some(part), |at| group_of(project, at.id()).and_then(|id| project.part(id)).map(|group| &**group));
    for at in groups.take(GROUP_DEPTH) {
        if let Some(own) = at.color.as_deref().filter(|colour| is_colour(colour)) {
            return Some(own);
        }
        if let Some(master) = master.filter(|_| at.id() == project.master.id()) {
            return Some(master);
        }
        last = at;
    }
    let place = project.parts.iter().position(|other| other.id() == last.id()).map_or(0, |at| at + 1);
    colour_by_place(None, place, hues)
}

/// Whether `part` is a folder: a group with no strip of its own.
pub(crate) fn is_folder(part: &Part) -> bool {
    part.graph.head.is_none()
}

/// Whether `part` is a group (`paw.groups.is_group`): a bus, or a folder.
pub(crate) fn is_group(part: &Part) -> bool {
    part.role() == Some(Role::Bus) || is_folder(part)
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
/// whether the cursor is on it, the name that its head shows in place
/// of the name of the part (`painter::shown_names`), and the subproject
/// that the window shows (none for the song).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeadRow<'a> {
    pub window: WindowId,
    pub part: Id,
    pub height: u16,
    pub selected: bool,
    pub name: Option<&'a str>,
    pub place: Option<Id>,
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
    /// Where the outputs and the sends of the project go, read once for
    /// the frame.
    pub routes: &'a Routes,
    /// How many places the song plays each subproject in, counted once
    /// for the frame.
    pub places: &'a Places,
    /// What the head of each part of a kind shows of its kind
    /// (`paw.part_kinds`), by part. A part that is not here has no kind.
    pub kinds: &'a HashMap<Id, KindShown>,
}

/// What the head of a part of a kind shows of its kind: the letter of a
/// kind that an extension defines (the piece `badge`), or the name of a
/// kind that no loaded extension defines, dim after the name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum KindShown {
    Letter(String),
    Absent(String),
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
    /// A hash of the name, the color and the role that the head shows,
    /// which a fold, a group or its members change.
    shown: u64,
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
    /// The heads that Lua draws, and their cells.
    pub lua: LuaHeads,
    /// How many heads it drew, and did not take from the kept rows.
    pub drawn: u64,
    /// How many timelines of rows it drew, and did not take from the kept
    /// rows.
    pub bodies_drawn: u64,
    /// How many rows of windows it gave, from the kept rows or drawn.
    pub rows_given: u64,
}

impl Closing for RowPainter {
    fn forget_window(&mut self, seat: SeatId, window: WindowId) {
        self.kept.retain(|place, _| place.window != window);
        self.bodies.retain(|place, _| place.window != window);
        self.lua.forget_window(seat, window);
    }
}

impl RowPainter {
    /// Forget each kept row: a highlight group changed.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
        self.bodies.clear();
        self.lua.forget();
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
        let master = row.part == project.master.id();
        let colour = if master { master_colour(part, sources)? } else { colour_of(session, part, sources)? };
        let role = head_role(project, sources.routes, part, row.place);
        let shown_kind = sources.kinds.get(&row.part);
        let shown = {
            let mut hash = FxHasher::default();
            (row.name, colour, role, shown_kind, session.freeze_played(row.part)).hash(&mut hash);
            hash.finish()
        };
        let index = project.parts.iter().position(|p| p.id() == row.part).map_or(0, |i| i + 1);
        let revisions = &session.doc.revisions;
        let stamp = Stamp {
            part: revisions.of(row.part),
            song: revisions.song(),
            index,
            look: sources.look_revision,
            full_colour: sources.full_colour,
            shown,
        };
        let place = Place { window: row.window, part: row.part, width, height: row.height, selected: row.selected };
        if self.kept.len() >= KEEP && !self.kept.contains_key(&place) {
            self.kept.clear();
        }
        match self.kept.entry(place) {
            Entry::Occupied(kept) if kept.get().0 == stamp => Ok(Rc::clone(&kept.get().1)),
            entry => {
                let kind = if master { HeadKind::Master } else { HeadKind::Part };
                let mut facts = head_facts(session, sources.routes, part, hue("fg", colour), row.name, role);
                facts.kind = shown_kind.cloned();
                let paint = HeadPaint { facts: &facts, look: sources.look, kind, width, height: row.height, selected: row.selected };
                let cells = Rc::new(paint.cells(sources.styles)?);
                self.drawn += 1;
                entry.insert_entry((stamp, Rc::clone(&cells)));
                Ok(cells)
            }
        }
    }
}

/// The color of `part`, when the painter draws its row.
///
/// # Errors
///
/// The part is one that the painter cannot draw.
fn colour_of<'a>(session: &'a Session, part: &'a Part, sources: &'a Sources) -> Result<&'a str, Decline> {
    let project = &session.doc.project;
    let id = part.id();
    if id == project.master.id() {
        return Err(Decline::Master);
    }
    if !matches!(part.role(), Some(Role::Strip | Role::Bus | Role::Vca)) && !is_folder(part) {
        return Err(Decline::OtherHead);
    }
    let colour = sources.look.colour(project, part);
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
        .filter_map(move |id| Some(look.colour(project, project.part(*id)?)))
        .chain(std::iter::once(master))
}

/// The color of the master.
///
/// # Errors
///
/// The color of the master has no highlight group yet.
fn master_colour<'a>(master: &'a Part, sources: &'a Sources) -> Result<&'a str, Decline> {
    let colour = master.color.as_deref().filter(|colour| is_colour(colour)).unwrap_or(sources.master_colour);
    if !is_colour(colour) || !(sources.known)(&hue("fg", colour)) {
        return Err(Decline::NoHue);
    }
    Ok(colour)
}

/// How many of the parts that a folder holds, at any depth, have the
/// switch that `on` reads on (`paw.groups.share`).
fn share(project: &Project, folder: Id, on: fn(&Part) -> bool) -> Share {
    let mut parts = Vec::new();
    folder_parts(project, folder, &mut parts, GROUP_DEPTH);
    match parts.iter().filter(|part| on(part)).count() {
        0 => Share::None,
        n if n == parts.len() => Share::All,
        _ => Share::Some,
    }
}

/// The parts of the folder `folder`, each folder in it replaced by its
/// parts (`paw.groups.folder_parts`).
fn folder_parts<'a>(project: &'a Project, folder: Id, out: &mut Vec<&'a Part>, depth: usize) {
    for member in project.parts.iter().filter(|part| part.parent == Some(folder)) {
        if is_folder(member) && depth > 0 {
            folder_parts(project, member.id(), out, depth - 1);
        } else if !is_folder(member) {
            out.push(member);
        }
    }
}

/// What `part` is to its head (`paw.head_kind`): a strip, the return row
/// of a subproject in the place `place` that the window shows, a bus with
/// the count of the sends that feed it, a VCA with the count of the parts
/// that it moves, or a folder with how many of its parts are muted and
/// soloed.
fn head_role(project: &Project, routes: &Routes, part: &Part, place: Option<Id>) -> HeadRole {
    if is_folder(part) {
        let id = part.id();
        return HeadRole::Folder { mute: share(project, id, Part::is_muted), solo: share(project, id, Part::solo) };
    }
    if part.role() == Some(Role::Bus) {
        let id = part.id();
        return HeadRole::Bus { fed: routes.sends_into(project, id) };
    }
    if part.role() == Some(Role::Vca) {
        return HeadRole::Vca { members: vca_members(project, part).count() };
    }
    if part.returned_nest().is_some() && crate::rows::shows_place(place, part) {
        return HeadRole::Return;
    }
    HeadRole::Strip
}

/// The parts that the VCA `vca` moves, in the order of the part list
/// (`paw.vca.members`).
fn vca_members<'a>(project: &'a Project, vca: &'a Part) -> impl Iterator<Item = &'a Part> + 'a {
    let head = vca.graph.head;
    project.parts.iter().map(AsRef::as_ref).filter(move |part: &&Part| head.is_some_and(|head| part.vcas().any(|node| node == head.get())))
}

/// What the head of `part` shows, in the color of the highlight group
/// `hue`, with the name `name` in place of the name of the part.
fn head_facts(session: &Session, routes: &Routes, part: &Part, hue: String, name: Option<&str>, role: HeadRole) -> HeadFacts {
    let project = &session.doc.project;
    let id = part.id();
    let name_of = |to: Id| project.part(to).map(|t| t.name.clone());
    let lanes: Vec<_> = part.curve_lanes().collect();
    HeadFacts {
        name: name.map_or_else(|| part.name.clone(), str::to_owned),
        role,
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
        sends: routes.sends(part).iter().filter_map(|send| Some((name_of(send.target)?, send.level))).collect(),
        devices: part.devices().iter().map(|device| session.device_shown_name(device).to_string()).collect(),
        hue,
        input_label: session.input_label(part.input().map(|input| input.to_string()).as_deref(), part.midi_input()),
        kind: None,
        frozen: session.freeze_played(id).and_then(Frozen::of),
        members: if matches!(role, HeadRole::Vca { .. }) { vca_members(project, part).map(|member| member.name.as_str()).collect::<Vec<_>>().join(" ") } else { String::new() },
    }
}
