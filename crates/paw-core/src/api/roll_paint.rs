//! `paw.api`: the painter of the piano roll (`crate::painter::RollGrid`).
//! A window of the roll asks it for its keys, its grid and its notes, and
//! draws them itself when the painter declines them (ADR 0153).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use paw_scene::cells::text_width;
use rustc_hash::{FxHashMap, FxHashSet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grid::{Highlights, Rect, Style};
use crate::keymap::NoteGrid;
use crate::model::nest::Timing;
use crate::model::{ControlKind, Id, Note, Project};
use crate::painter::{BehindNote, ControlMove, Controller, Crossed, CurveCursor, GridShows, LaneAlong, LaneBody, LaneHere, LaneNote, LegendEntry, LiveOverlay, Notice, PitchLine, PlacedNote, Playhead, RollGrid, RollKeys, RollLaneCells, RollLook, Spot, TimeAxis, draw_note, hue_groups, legend_cells, part_colour, roll_stamp, shade_group, RollPainter};
use crate::rows::WindowTime;
use crate::rows::pitch::PitchRow;
use crate::session::notes::NoteRange;
use crate::session::{ContextAsk, Document, Plays, PlaysAsk, RollContext, Session, StackLook, bends};
use crate::view_state::{WindowId, beat_of, tick_of};

use super::{LuaResult, Shared};
use super::painter::{PaintRect, show_live};
use super::typed::Data;

/// A window of the piano roll as the view lays it out.
#[derive(Clone, Deserialize, JsonSchema)]
#[schemars(rename = "RollPaint")]
pub(crate) struct RollPaint {
    window: WindowId,
    /// The cells of the grid on the screen, the columns of the keys at its
    /// left, the line of the ruler over it, and the cells that the window
    /// may draw on.
    grid: PaintRect,
    keys: i32,
    ruler: i32,
    clip: PaintRect,
    /// The lines of a row of pitch, the columns of a beat, the beat at the
    /// left edge (from the start of the active clip) and the start of the
    /// active clip in the time of the window.
    per: i32,
    zoom: f64,
    scroll: f64,
    start: f64,
    /// How the window counts time.
    #[serde(default)]
    place: WindowTime,
    /// The beats of the clips edited, from the start of the active clip.
    lo: f64,
    hi: f64,
    /// The pitch of the top row, and the rows that show.
    top: u8,
    rows: u32,
    /// The note grid of the window: nil for a grid of frames or seconds.
    #[serde(default)]
    time: Option<NoteGrid>,
    /// The clips whose notes show: each with its offset in beats from the
    /// start of the active clip.
    portions: Vec<Portion>,
    /// The notes of the selection of visual mode.
    #[serde(default)]
    chosen: Vec<ChosenNote>,
    cursor: RollCursorAt,
    /// What the instrument calls its keys, and the keys that the notes of
    /// the clips edited sound at the cursor. The painter adds the keys of
    /// the notes behind them (`context`).
    #[serde(default)]
    names: Vec<KeyName>,
    #[serde(default)]
    sounding: Vec<u8>,
    /// The lanes under the grid, from the top.
    #[serde(default)]
    lanes: Vec<LanePaint>,
    /// What the window asks for the notes of other parts behind its
    /// notes, or nil when it shows none.
    #[serde(default)]
    context: Option<ContextAsk>,
    /// How the window shows what the modifier stacks of its clips play,
    /// or nil when it shows the notes alone.
    #[serde(default)]
    stack: Option<StackLook>,
    /// The line of the legend of the stacks under the lanes, or nil.
    #[serde(default)]
    legend: Option<LegendPaint>,
    /// The take that the window shows behind its notes as ghosts, or nil.
    #[serde(default)]
    ghost_take: Option<GhostTake>,
    /// The lines that say what a derived take is, over the grid, or nil.
    #[serde(default)]
    notice: Option<Notice>,
    /// The lines of pitch over the rows, over the notes and under the
    /// cursor.
    #[serde(default)]
    lines: Vec<PitchLine>,
}

/// The take that a window shows behind its notes as ghosts: its number,
/// from 1, and the clips whose take of that number shows, each with its
/// offset in beats from the start of the active clip.
#[derive(Clone, Deserialize, JsonSchema)]
#[schemars(rename = "RollGhostTake")]
pub(crate) struct GhostTake {
    take: usize,
    clips: Vec<GhostClip>,
}

/// A clip whose take shows behind the notes, and its offset in beats from
/// the start of the active clip.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[schemars(rename = "RollGhostClip")]
pub(crate) struct GhostClip {
    clip: Id,
    offset: f64,
}

/// The line of the legend of the stacks: its cells on the screen and its
/// entries, from the left.
#[derive(Clone, Deserialize, JsonSchema)]
#[schemars(rename = "RollLegend")]
pub(crate) struct LegendPaint {
    place: PaintRect,
    entries: Vec<LegendEntry>,
}

/// A lane under the grid of the roll: its kind (and the number of the
/// controller of a lane of control changes), its cells on the screen from
/// the left edge of the window, the text of its name, and whether it has
/// the keys. `chosen` holds what visual mode chose in the active clip: the
/// ids of the notes for a lane of velocity, with the text of their
/// velocities, or the places of the moves (from 1) for a lane of a
/// controller. A lane of a controller that has the keys has the cursor of
/// its curve. With `pictured`, the pixels of the view show its curve under
/// the cells. A lane of a kind of Lua that the kernel draws gives what it
/// shows along its time (`along`) and of the cursor (`here`); a move of the
/// cursor gives `here` again.
#[derive(Clone, Deserialize, JsonSchema)]
#[schemars(rename = "RollLane")]
pub(crate) struct LanePaint {
    kind: String,
    #[serde(default)]
    number: Option<u8>,
    place: PaintRect,
    name: String,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    chosen: Vec<u64>,
    #[serde(default)]
    chosen_text: Option<String>,
    #[serde(default)]
    cursor: Option<LaneCursor>,
    #[serde(default)]
    pictured: bool,
    #[serde(default)]
    along: Option<LaneAlong>,
    #[serde(default)]
    here: Option<LaneHere>,
}

/// The cursor of the curve of a lane: the value of the controller there,
/// and its highlight group.
#[derive(Clone, Deserialize, JsonSchema)]
#[schemars(rename = "RollLaneCursor")]
pub(crate) struct LaneCursor {
    value: f64,
    style: String,
}

/// What a lane under the grid shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LaneShows {
    Velocity,
    Control(Controller),
    Program,
    Described,
}

impl LanePaint {
    /// What the lane shows, or None for a kind that the painter does not draw.
    fn shows(&self) -> Option<LaneShows> {
        match (self.kind.as_str(), self.number) {
            ("velocity", _) => Some(LaneShows::Velocity),
            ("cc", Some(number)) => Some(LaneShows::Control(Controller::Cc(number))),
            ("bend", _) => Some(LaneShows::Control(Controller::Bend)),
            ("pressure", _) => Some(LaneShows::Control(Controller::Pressure)),
            ("program", _) => Some(LaneShows::Program),
            _ if self.along.is_some() || self.here.is_some() => Some(LaneShows::Described),
            _ => None,
        }
    }
}

/// What the model gives a lane of a controller or of the program: the
/// controller, its moves and the length of the clip, or the program
/// changes.
enum LaneData {
    Velocity,
    Control(Controller, Vec<ControlMove>, f64),
    Program(Vec<(f64, u8)>),
    Described,
}

/// The bars of the notes and the ticks of what the stacks play, for a lane
/// of velocity.
#[derive(Clone, Copy)]
struct VelocityShown<'a> {
    notes: &'a [LaneNote],
    ticks: &'a [(i32, u8)],
}

impl LaneData {
    /// What the lane `lane` draws of this data: `velocity` holds the bars
    /// of the notes and the ticks of what the stacks play, and `style` is
    /// the color of the clip that the window edits.
    fn body<'a>(&'a self, lane: &'a LanePaint, velocity: VelocityShown<'a>, style: &'a str) -> LaneBody<'a> {
        match self {
            LaneData::Velocity => LaneBody::Velocity { notes: velocity.notes, ticks: velocity.ticks, chosen: lane.chosen_text.as_deref() },
            LaneData::Control(controller, moves, length) => {
                let cursor = lane.cursor.as_ref().map(|cursor| CurveCursor { value: cursor.value, style: &cursor.style });
                LaneBody::Control { controller: *controller, moves, length: *length, style, cursor, pictured: lane.pictured }
            }
            LaneData::Program(changes) => LaneBody::Program { changes, style },
            LaneData::Described => LaneBody::Described { along: lane.along.as_ref(), here: lane.here.as_ref() },
        }
    }
}

/// The data of the lane `lane` that shows `shows` in the clip `clip`: its
/// moves with no key, in the order of their start.
fn lane_data(doc: &Document, clip: Id, lane: &LanePaint, shows: LaneShows) -> Result<LaneData, &'static str> {
    let read = "a clip whose moves cannot be read";
    let own = || -> Result<_, &'static str> {
        let controls = doc.clip_controls(clip).map_err(|_| read)?;
        Ok(controls.iter().enumerate().filter(|(_, control)| control.key.is_none()))
    };
    match shows {
        LaneShows::Described => doc.project.clip(clip).map(|_| LaneData::Described).ok_or(read),
        LaneShows::Velocity => own().map(|_| LaneData::Velocity),
        LaneShows::Program => Ok(LaneData::Program(own()?.filter_map(|(_, control)| match control.what {
            ControlKind::Program { program, .. } => Some((control.start, program)),
            _ => None,
        }).collect())),
        LaneShows::Control(controller) => {
            let length = doc.project.clip(clip).ok_or(read)?.length;
            let chosen: HashSet<u64> = lane.chosen.iter().copied().collect();
            let moves = own()?
                .filter(|(_, control)| match (controller, control.what) {
                    (Controller::Cc(number), ControlKind::Cc { number: own }) => number == own,
                    (Controller::Bend, ControlKind::Bend) | (Controller::Pressure, ControlKind::Pressure) => true,
                    _ => false,
                })
                .map(|(place, control)| ControlMove { start: control.start, value: control.value, chosen: u64::try_from(place + 1).is_ok_and(|place| chosen.contains(&place)) })
                .collect();
            Ok(LaneData::Control(controller, moves, length))
        }
    }
}

/// Where the cursor of the roll is: its pitch, its beat, the first line of its row
/// in the grid, its cells along the grid, their highlight group, whether
/// the cell shows (not on a note), the note that shows it in place (its
/// clip and its place, from 1), and the ranges of visual mode in the cells
/// of the grid.
#[derive(Clone, Deserialize, JsonSchema)]
#[schemars(rename = "RollCursorAt")]
pub(crate) struct RollCursorAt {
    pitch: i32,
    /// The beat of the cursor from the start of the active clip.
    #[serde(default)]
    beat: f64,
    line: i32,
    x: i32,
    w: i32,
    style: String,
    #[serde(default)]
    shown: bool,
    #[serde(default)]
    note: Option<NoteKey>,
    #[serde(default)]
    ranges: Vec<RangeFill>,
}

/// A clip whose notes the roll shows: its id, its offset in beats from the
/// start of the active clip, the entries of its stack that the roll edits
/// as its notes (`paw.modifiers.prefix`), and whether it plays a derived
/// take, which the roll shows and does not edit.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[schemars(rename = "RollPortion")]
pub(crate) struct Portion {
    clip: Id,
    offset: f64,
    #[serde(default)]
    ink: usize,
    #[serde(default)]
    locked: bool,
}

/// A note of the selection: its clip, its id, and whether it is the first
/// of a set of more than one.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
pub(crate) struct ChosenNote {
    clip: Id,
    id: u64,
    #[serde(default)]
    primary: bool,
}

/// A note by its clip and its place there, from 1.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
pub(crate) struct NoteKey {
    clip: Id,
    place: usize,
}

/// A range of visual mode: cells of the grid and their highlight group.
#[derive(Clone, Deserialize, JsonSchema)]
pub(crate) struct RangeFill {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    style: String,
}

/// What an instrument calls the key `pitch`.
#[derive(Clone, Deserialize, JsonSchema)]
pub(crate) struct KeyName {
    pitch: u8,
    name: String,
}

/// What the painter gives the view: why it declined the window, or the
/// notes that it drew (for the hits of the view), how many live parts paw
/// added, and the lanes of a kind that it does not draw (their places in
/// `lanes`, from 1), which the view draws.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "RollPainted")]
pub(crate) struct RollPainted {
    #[serde(skip_serializing_if = "Option::is_none")]
    declined: Option<String>,
    notes: Vec<NoteDrawn>,
    live: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lanes_left: Vec<usize>,
}

/// A note that the painter drew: its clip, its place (from 1), its pitch,
/// its start in beats of the active clip and its length.
#[derive(Serialize, JsonSchema)]
pub(crate) struct NoteDrawn {
    clip: Id,
    place: usize,
    pitch: u8,
    start: f64,
    length: f64,
}

impl RollPainted {
    fn declined(reason: &str) -> Self {
        Self { declined: Some(reason.to_owned()), notes: Vec::new(), live: 0, lanes_left: Vec::new() }
    }
}

/// What a paint does with the playhead.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlays {
    /// A live part of the screen.
    Live,
    /// Cells of the frame.
    Cells,
    /// None: it is the live part of the frame before (a move of the cursor).
    Kept,
}

/// The color shades of the clips of a window, by clip: its highlight
/// groups by their role.
type Shades = HashMap<Id, BTreeMap<String, String>>;

/// What the stacks of each clip of a window play, by clip.
type PlaysByClip = HashMap<Id, Rc<Plays>>;

/// What a window draws its notes with: the glyphs of its look and the
/// shades of its clips.
#[derive(Clone, Copy)]
struct Dress<'a> {
    look: &'a RollLook,
    shades: &'a Shades,
}

/// What a window draws the notes of other parts with: the glyphs of its
/// look and the shade `body` of the color of each part.
#[derive(Clone, Copy)]
struct Others<'a> {
    look: &'a RollLook,
    bodies: &'a FxHashMap<Id, Rc<str>>,
}

impl Dress<'_> {
    /// The shade `body` of the color of the clip or the part `of`.
    fn body(&self, of: Id) -> Result<Rc<str>, &'static str> {
        self.shades.get(&of).and_then(|groups| groups.get("body")).map(|body| Rc::from(body.as_str())).ok_or("a clip of no part")
    }
}

/// A stretch of the beats of a clip.
#[derive(Clone, Copy)]
struct Span {
    from: f64,
    to: f64,
}

/// A window laid out on the grid that the painter makes of it.
#[derive(Clone, Copy)]
struct Shown<'a, 'g> {
    session: &'a Session,
    paint: &'a RollPaint,
    grid: &'a RollGrid<'g>,
}

/// What the lanes of velocity show beside the notes: the ids that visual
/// mode chose in the active clip, and what the stacks play.
#[derive(Clone, Copy)]
struct LaneInput<'a> {
    chosen: &'a HashSet<u64>,
    plays: &'a PlaysByClip,
}

impl Shown<'_, '_> {
    /// The notes of the window on the rows of its grid, with their style,
    /// and what the view hits; or why the painter declines them.
    fn notes(&self, plays: &PlaysByClip, styles: &dyn Fn(Id, u8) -> Option<String>) -> Result<(Vec<PlacedNote>, Vec<NoteDrawn>), &'static str> {
        let (paint, grid) = (self.paint, self.grid);
        if paint.stack == Some(StackLook::Played) {
            return Ok((Vec::new(), Vec::new()));
        }
        let span = grid.axis.beats(f64::from(grid.width));
        let low = grid.rows.last().map_or(0, |row| row.pitch.saturating_sub(row.count.saturating_sub(1)));
        let high = grid.rows.first().map_or(127, |row| row.pitch);
        let chosen: HashMap<(Id, u64), bool> = paint.chosen.iter().map(|note| ((note.clip, note.id), note.primary)).collect();
        let mut placed = Vec::new();
        let mut drawn = Vec::new();
        for portion in paint.portions.iter().filter(|portion| !portion.locked) {
            let range = NoteRange { from: Some(paint.scroll - portion.offset), to: Some(paint.scroll + span - portion.offset), low: Some(low), high: Some(high) };
            let notes = self.session.doc.clip_notes_in(portion.clip, &range).map_err(|_| "a clip whose notes cannot be read")?;
            let bent = bends_of(&self.session.doc, portion.clip, notes.iter().map(|(_, note)| *note))?;
            let dropped: FxHashSet<u64> = plays.get(&portion.clip).map(|plays| plays.dropped.iter().copied().collect()).unwrap_or_default();
            for (place, note) in notes {
                let start = note.start + portion.offset;
                let (x, y, w) = match grid.spot(start, note.length, note.pitch) {
                    Spot::On(x, y, w) => (x, y, w),
                    Spot::Off => continue,
                    Spot::Folded => return Err("a note in a folded row"),
                };
                let style = match chosen.get(&(portion.clip, note.id)) {
                    Some(true) => "VisualPrimary".to_owned(),
                    Some(false) => "Visual".to_owned(),
                    None => styles(portion.clip, note.velocity.0).ok_or("a clip of no part")?,
                };
                let label = note_label(note);
                placed.push(PlacedNote { x, y, w, label, late: grid.late(start), style, clip: portion.clip, place: place + 1, bend: bent.get(&note.id).copied(), dropped: dropped.contains(&note.id) });
                drawn.push(NoteDrawn { clip: portion.clip, place: place + 1, pitch: note.pitch, start, length: note.length });
            }
        }
        Ok((placed, drawn))
    }

    /// What shows behind the notes over `span` beats, in the order that it
    /// draws: the notes of other parts of `context` in the colors of
    /// `others`, then the ghosts of the stacks and the takes in the colors
    /// of the clips (`own`). Gives the stack too, with its ghosts moved out.
    fn behind(&self, painter: &mut RollPainter, context: Option<&RollContext>, span: f64, others: Others<'_>, own: Dress<'_>) -> Result<(Vec<BehindNote>, Stack), String> {
        let from = self.paint.scroll;
        let mut behind = context.map(|context| behind_of(self.grid, context, Span { from, to: from + span }, others)).transpose()?.unwrap_or_default();
        let mut stack = self.stack(painter, span, own)?;
        behind.append(&mut stack.ghosts);
        behind.extend(self.takes(own)?);
        Ok((behind, stack))
    }

    /// What the stacks of the window play, and the ghosts and the ticks
    /// that it shows of it, over `span` beats.
    fn stack(&self, painter: &mut RollPainter, span: f64, dress: Dress<'_>) -> Result<Stack, String> {
        let plays = plays_of(self.session, painter, self.paint, span)?;
        let ghosts = self.ghosts(&plays, dress)?;
        let axis = self.grid.axis;
        let ticks = self
            .paint
            .portions
            .iter()
            .filter_map(|portion| Some((portion, plays.get(&portion.clip)?)))
            .flat_map(|(portion, plays)| plays.velocities.iter().map(move |change| (axis.x_of(change.note.start + portion.offset), change.note.velocity.0)))
            .collect();
        Ok(Stack { plays, ghosts, ticks })
    }

    /// The notes of what plays of `plays` that show on the grid, as the
    /// ghosts behind the notes: each in the shade `body` of the color of
    /// its part, with its name when it is longer than the name.
    fn ghosts(&self, plays: &PlaysByClip, dress: Dress<'_>) -> Result<Vec<BehindNote>, &'static str> {
        let mut out = Vec::new();
        for portion in self.paint.portions.iter().filter(|portion| !portion.locked) {
            let Some(plays) = plays.get(&portion.clip) else { continue };
            let style = dress.body(portion.clip)?;
            for ghost in &plays.ghosts {
                let note = &ghost.note;
                let Spot::On(x, y, w) = self.grid.spot(note.start + portion.offset, note.length, note.pitch) else { continue };
                let name = paw_types::pitch::name(i32::from(note.pitch));
                let label = (w > text_width(&name)).then_some(name);
                out.push(BehindNote { x, y, w, glyph: dress.look.ghost, style: Rc::clone(&style), label });
            }
        }
        Ok(out)
    }

    /// The notes of the layer of the takes behind the notes: the notes of
    /// the take of the ghosts of each clip that shows it, in `Faint`, then
    /// the notes of each clip that plays a derived take, in the shade
    /// `body` of the color of the part of the active clip.
    fn takes(&self, dress: Dress<'_>) -> Result<Vec<BehindNote>, &'static str> {
        let (paint, grid) = (self.paint, self.grid);
        let span = Span { from: paint.scroll, to: paint.scroll + grid.axis.beats(f64::from(grid.width)) };
        let mut out = Vec::new();
        if let Some(ghost) = &paint.ghost_take {
            let faint: Rc<str> = Rc::from("Faint");
            for clip in &ghost.clips {
                let notes = self.session.doc.clip_take_notes(clip.clip, ghost.take).map_err(|_| "a take whose notes cannot be read")?;
                out.extend(behind_notes(grid, notes, clip.offset, span).map(|(x, y, w)| BehindNote { x, y, w, glyph: dress.look.take, style: Rc::clone(&faint), label: None }));
            }
        }
        let mut locked = paint.portions.iter().filter(|portion| portion.locked).peekable();
        if locked.peek().is_none() {
            return Ok(out);
        }
        let active = paint.portions.first().map(|portion| portion.clip);
        let body = dress.body(active.ok_or("a clip of no part")?)?;
        for portion in locked {
            let notes = self.session.doc.clip_notes(portion.clip).map_err(|_| "a clip whose notes cannot be read")?;
            out.extend(behind_notes(grid, notes, portion.offset, span).map(|(x, y, w)| BehindNote { x, y, w, glyph: dress.look.derived, style: Rc::clone(&body), label: None }));
        }
        Ok(out)
    }

    /// The notes of the lanes of velocity: each note of the clips of the
    /// window that starts in the beats that the grid shows, at the column
    /// of its start, in the color of its part.
    fn lane_notes(&self, input: LaneInput<'_>, styles: &dyn Fn(Id) -> Option<String>) -> Result<Vec<LaneNote>, &'static str> {
        let (paint, axis) = (self.paint, self.grid.axis);
        let span = axis.beats(f64::from(self.grid.width));
        let mut out = Vec::new();
        for (index, portion) in paint.portions.iter().enumerate() {
            let range = NoteRange { from: Some(paint.scroll - portion.offset), to: Some(paint.scroll + span - portion.offset), low: None, high: None };
            let notes = self.session.doc.clip_notes_in(portion.clip, &range).map_err(|_| "a clip whose notes cannot be read")?;
            let style = styles(portion.clip).ok_or("a clip of no part")?;
            for (place, note) in notes {
                let under = paint.cursor.note == Some(NoteKey { clip: portion.clip, place: place + 1 });
                let chosen = index == 0 && input.chosen.contains(&note.id);
                let plays = input.plays.get(&portion.clip).and_then(|plays| plays.velocity_of(note.id));
                out.push(LaneNote { x: axis.x_of(note.start + portion.offset), velocity: note.velocity.0, style: style.clone(), chosen, under, plays });
            }
        }
        Ok(out)
    }
}

/// The label of a note: the tag of its attribute, else its lyric, else the
/// name of its pitch.
fn note_label(note: &Note) -> String {
    if let Some(tag) = note.attr.and_then(|attr| paw_types::articulation::tag(attr.into())) {
        return tag;
    }
    match note.lyric.as_deref() {
        Some(lyric) if !lyric.is_empty() => lyric.to_owned(),
        _ => paw_types::pitch::name(i32::from(note.pitch)),
    }
}

/// The cells on `grid` of each note of `notes`, from a clip `offset` beats
/// from the start of the active clip, that sounds in `span` on a row that
/// shows.
fn behind_notes<'a>(grid: &'a RollGrid<'_>, notes: impl IntoIterator<Item = &'a Note>, offset: f64, span: Span) -> impl Iterator<Item = (i32, i32, i32)> {
    notes
        .into_iter()
        .map(move |note| (note.start + offset, note))
        .take_while(move |(start, _)| *start < span.to)
        .filter(move |(start, note)| start + note.length > span.from)
        .filter_map(|(start, note)| match grid.spot(start, note.length, note.pitch) {
            Spot::On(x, y, w) => Some((x, y, w)),
            Spot::Off | Spot::Folded => None,
        })
}

/// The own bend of each note of `notes` of the clip `clip` that has one:
/// whether it ends up.
fn bends_of<'a>(doc: &Document, clip: Id, notes: impl Iterator<Item = &'a Note>) -> Result<FxHashMap<u64, bool>, &'static str> {
    let read = "a clip whose moves cannot be read";
    let controls = doc.clip_controls(clip).map_err(|_| read)?;
    if !controls.iter().any(|control| control.what == ControlKind::Bend && control.key.is_some()) {
        return Ok(FxHashMap::default());
    }
    let owners = doc.clip_control_owners(clip).map_err(|_| read)?;
    let notes: Vec<Note> = notes.cloned().collect();
    Ok(bends(&notes, controls, &owners))
}

/// What the stacks of each clip of `paint` play in the beats that show,
/// when the window shows what plays. `painter` keeps it while the session
/// gives the same key: a move of the cursor reads it again at no cost.
fn plays_of(session: &Session, painter: &mut RollPainter, paint: &RollPaint, span: f64) -> Result<PlaysByClip, String> {
    let Some(look) = paint.stack else { return Ok(HashMap::new()) };
    let unread = |error: anyhow::Error| format!("what the stacks play cannot be read: {error}");
    paint
        .portions
        .iter()
        .map(|portion| {
            let from = paint.scroll - portion.offset;
            let ask = PlaysAsk { from, to: from + span, ink: portion.ink, look };
            let key = session.plays_key(portion.clip, ask).map_err(unread)?;
            let plays = painter.plays(paint.window, portion.clip, key, || session.roll_plays(portion.clip, ask)).map_err(unread)?;
            Ok((portion.clip, plays))
        })
        .collect()
}

/// What the stacks of the window play: the plays of each clip, the ghosts
/// of the notes that they move or make, and the ticks of the velocities
/// that they change, by column.
struct Stack {
    plays: PlaysByClip,
    ghosts: Vec<BehindNote>,
    ticks: Vec<(i32, u8)>,
}

/// The highlight group of a note of the velocity `velocity` in the shades
/// `groups` of its part (`paw.draw.note_style`).
fn note_style(groups: &BTreeMap<String, String>, velocity: u8) -> Option<String> {
    let shade = match velocity {
        90.. => "note",
        50.. => "note_soft",
        _ => "note_faint",
    };
    groups.get(shade).cloned()
}

/// The rows of `rows` that a window shows from the row of `top`, as many
/// as `count`: from the row of `top`, else from higher up so that the
/// last row is the lowest. None when `top` has no row of its own there.
fn shown_rows(rows: &[PitchRow], near: usize, top: u8, count: u32) -> Option<&[PitchRow]> {
    let count = usize::try_from(count).ok()?.min(rows.len());
    let first = near.min(rows.len() - count);
    let shown = &rows[first..first + count];
    (shown.first()?.pitch == top).then_some(shown)
}

/// The steps of the grid `time` that `axis` shows on `width` columns, as
/// `steps_line` of the roll: when a beat is 8 columns or more and a step
/// is shorter than a beat. `start` is the start of the active clip.
fn steps_of(time: Option<&NoteGrid>, axis: TimeAxis<'_>, width: i32, start: f64) -> Option<Vec<i32>> {
    let time = time?;
    let quarter = f64::from(crate::clipfile::TPQ);
    if axis.zoom() < 8.0 || time.step_ticks() / quarter >= 1.0 {
        return None;
    }
    let origin = tick_of(start);
    let from = origin + tick_of(axis.left());
    let to = from + tick_of(axis.beats(f64::from(width)));
    Some(time.lines(from, to).map(|t| axis.x_of(beat_of(t - origin))).filter(|&x| x >= 0 && x < width).collect())
}

/// The styles of the groups that one paint reads, each found once in the
/// highlights: the paint reads a group for each note and each step of
/// each row that it fills.
struct Styles<'a> {
    highlights: &'a Highlights,
    read: RefCell<FxHashMap<Box<str>, Style>>,
}

impl Styles<'_> {
    fn get(&self, name: &str) -> Style {
        if let Some(style) = self.read.borrow().get(name) {
            return *style;
        }
        let style = self.highlights.get(name);
        self.read.borrow_mut().insert(name.into(), style);
        style
    }
}

/// The context of `paint`: the one that the painter keeps for its window
/// while the session gives it the same key, else the new one, which the
/// painter then keeps. None when the window asks for no context.
fn context_of(sh: &Shared, session: &Session, paint: &RollPaint) -> Result<Option<Rc<RollContext>>, String> {
    let Some(ask) = &paint.context else { return Ok(None) };
    let kept = sh.screen.roll.borrow().context(paint.window);
    let fresh = session.roll_context(ask, kept.as_ref().map(|kept| kept.key)).map_err(|error| format!("notes of other parts that cannot be read: {error}"))?;
    let Some(fresh) = fresh else { return Ok(kept) };
    let fresh = Rc::new(fresh);
    sh.screen.roll.borrow_mut().keep_context(paint.window, Rc::clone(&fresh));
    Ok(Some(fresh))
}

/// The notes of `context` that show on `grid` from the beat `from` to the
/// beat `to`, each in the shade `body` of the color of its part.
fn behind_of(grid: &RollGrid<'_>, context: &RollContext, span: Span, others: Others<'_>) -> Result<Vec<BehindNote>, &'static str> {
    let mut out = Vec::new();
    for note in context.notes.iter().filter(|note| note.start < span.to && note.start + note.length > span.from) {
        let Spot::On(x, y, w) = grid.spot(note.start, note.length, note.pitch) else { continue };
        let style = others.bodies.get(&note.part).ok_or("a part of no colour behind the notes")?;
        out.push(BehindNote { x, y, w, glyph: others.look.context, style: Rc::clone(style), label: None });
    }
    Ok(out)
}

/// The color of each part of `context`: of the part of the active clip,
/// and of each part near the roll.
fn context_colours(context: &RollContext, active: Option<Id>) -> Vec<(Id, String)> {
    let parts = context.parts.iter().filter_map(|part| Some((part.id, part.color.clone()?)));
    active.zip(context.color.clone()).into_iter().chain(parts).collect()
}

/// Draw the keys, the grid and the notes of `paint`, the ranges and the
/// cursor over them, and the playhead; or nothing when the painter
/// declines the window.
fn paint_roll(sh: &Shared, paint: &RollPaint, overlays: Overlays) -> RollPainted {
    let read = super::roll::read(sh, paint.window);
    let map = &read.map;
    let shows: Vec<Option<LaneShows>> = paint.lanes.iter().map(LanePaint::shows).collect();
    let lanes_left: Vec<usize> = shows.iter().enumerate().filter(|(_, shows)| shows.is_none()).map(|(at, _)| at + 1).collect();
    let drawn_lanes: Vec<(&LanePaint, LaneShows)> = paint.lanes.iter().zip(&shows).filter_map(|(lane, shows)| Some((lane, (*shows)?))).collect();
    let Some(rows) = shown_rows(&map.rows, map.near(i64::from(paint.top)), paint.top, paint.rows) else {
        return RollPainted::declined("the rows of the window changed");
    };
    if map.clips.iter().any(|clip| clip.shift != 0) {
        return RollPainted::declined("a clip whose stack moves its pitches");
    }
    let views = sh.views.borrow();
    let Some((description, look_revision)) = views.get("pianoroll") else {
        return RollPainted::declined("the view gives no glyphs");
    };
    let Ok(look) = RollLook::of(description) else {
        return RollPainted::declined("the view gives no glyphs");
    };
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let timing = paint.place.clock(project).timing();
    let context = match context_of(sh, &session, paint) {
        Ok(context) => context,
        Err(reason) => return RollPainted::declined(&reason),
    };
    let found: Vec<(Id, String)> = paint.portions.iter().filter_map(|portion| Some((portion.clip, colour_of_clip(sh, project, portion.clip)?))).collect();
    let groups = shades(sh, &found);
    let active = paint.context.as_ref().and_then(|ask| project.find_clip(ask.active)).map(|(part, _)| part);
    let context_bodies = context.as_deref().map(|context| bodies(sh, &context_colours(context, active))).unwrap_or_default();
    let styles_of = |clip: Id, velocity: u8| groups.get(&clip).and_then(|groups| note_style(groups, velocity));
    let axis = TimeAxis::new(paint.scroll, paint.zoom, &[]);
    let area = Rect::from(paint.grid);
    let width = area.w;
    let song = TimeAxis::new(paint.start + paint.scroll, paint.zoom, &[]);
    let bars: Vec<(i32, bool)> = song.grid_lines((project.tempo_map(), 0.0), width).into_iter().map(|(beat, bar)| (song.x_of(beat), bar)).collect();
    let steps = steps_of(paint.time.as_ref(), axis, width, paint.start);
    let grid = RollGrid { rows, per: paint.per, width, lines: area.h, axis, bars: &bars, steps: steps.as_deref(), clips: (axis.x_of(paint.lo), axis.x_of(paint.hi)) };
    let span = axis.beats(f64::from(width));
    let shown = Shown { session: &session, paint, grid: &grid };
    let (behind, Stack { plays, ticks, .. }) = match shown.behind(&mut sh.screen.roll.borrow_mut(), context.as_deref(), span, Others { look: &look, bodies: &context_bodies }, Dress { look: &look, shades: &groups }) {
        Ok(behind) => behind,
        Err(reason) => return RollPainted::declined(&reason),
    };
    let (notes, drawn) = match shown.notes(&plays, &styles_of) {
        Ok(notes) => notes,
        Err(reason) => return RollPainted::declined(reason),
    };
    let fg = |clip: Id| groups.get(&clip).and_then(|groups| groups.get("fg").cloned());
    let chosen: HashSet<u64> = drawn_lanes.iter().filter(|(_, shows)| *shows == LaneShows::Velocity).flat_map(|(lane, _)| lane.chosen.iter().copied()).collect();
    let lane_notes = if drawn_lanes.iter().any(|(_, shows)| *shows == LaneShows::Velocity) {
        match shown.lane_notes(LaneInput { chosen: &chosen, plays: &plays }, &fg) {
            Ok(notes) => notes,
            Err(reason) => return RollPainted::declined(reason),
        }
    } else { Vec::new() };
    let active = paint.portions.first().map(|portion| portion.clip);
    let lane_data = match active.map(|clip| drawn_lanes.iter().map(|(lane, shows)| lane_data(&session.doc, clip, lane, *shows)).collect::<Result<Vec<LaneData>, _>>()).transpose() {
        Ok(data) => data.unwrap_or_default(),
        Err(reason) => return RollPainted::declined(reason),
    };
    let Some(fg_active) = active.map_or(Some(String::new()), fg) else {
        return RollPainted::declined("a clip of no part");
    };
    drop(session);
    let highlights = sh.screen.highlights.borrow();
    let read = Styles { highlights: &highlights, read: RefCell::default() };
    let styles = |name: &str| read.get(name);
    let shows = GridShows { behind: &behind, notice: paint.notice.as_ref(), notes: &notes };
    let stamp = roll_stamp(&grid, shows, &look, look_revision, highlights.full_colour);
    let body = sh.screen.roll.borrow_mut().grid(paint.window, stamp, || grid.cells(shows, &look, &styles));
    let names: HashMap<u8, String> = paint.names.iter().map(|key| (key.pitch, key.name.clone())).collect();
    let sounding = sounding_with(&paint.sounding, context.as_deref(), paint.cursor.beat);
    let keys = RollKeys { rows, per: paint.per, width: paint.keys, lines: area.h, cursor: paint.cursor.pitch, names: &names, sounding: &sounding };
    let keys = keys.cells(&look, &styles);
    let clip = Rect::from(paint.clip);
    {
        let mut screen = sh.screen.grid.borrow_mut();
        screen.put_cells(&keys, area.x - paint.keys, area.y, clip);
        screen.put_cells(&body, area.x, area.y, clip.intersect(&area));
        let mut over = screen.cells_at(area.x, area.y, u16::try_from(area.w.max(0)).unwrap_or(0), u16::try_from(area.h.max(0)).unwrap_or(0));
        draw_over(&mut over, paint, &grid, &notes, &look, &styles);
        screen.put_cells(&over, area.x, area.y, clip.intersect(&area));
        for ((lane, _), data) in drawn_lanes.iter().zip(&lane_data) {
            let place = Rect::from(lane.place);
            let body = data.body(lane, VelocityShown { notes: &lane_notes, ticks: &ticks }, &fg_active);
            let cells = RollLaneCells { names: paint.keys, width, total: place.w, rows: place.h, bars: &bars, axis, cursor: paint.cursor.beat, name: &lane.name, focused: lane.focused, body };
            screen.put_cells(&cells.cells(&look, &styles), place.x, place.y, clip);
        }
        if let Some(legend) = &paint.legend {
            let place = Rect::from(legend.place);
            screen.put_cells(&legend_cells(place.w, &legend.entries, &styles), place.x, place.y, clip);
        }
    }
    drop(highlights);
    let live = match overlays {
        Overlays::Kept => false,
        Overlays::Live | Overlays::Cells => show_live(sh, LiveOverlay::Playhead(playhead(paint, &look, (area, clip), shows, timing, overlays == Overlays::Live)), overlays == Overlays::Live),
    };
    RollPainted { declined: None, notes: drawn, live: u32::from(live), lanes_left }
}

/// The keys that sound at `beat`: those of the clips edited (`own`), and
/// those of the notes of `context` that start at it or before and end
/// after it.
fn sounding_with(own: &[u8], context: Option<&RollContext>, beat: f64) -> Vec<u8> {
    const EPS: f64 = 1e-9;
    let behind = context.into_iter().flat_map(|context| &context.notes).filter(|note| beat >= note.start - EPS && beat < note.start + note.length - EPS).map(|note| note.pitch);
    own.iter().copied().chain(behind).collect()
}

/// The color of the part of the clip `clip`, by the theme of the kernel.
fn colour_of_clip(sh: &Shared, project: &Project, clip: Id) -> Option<String> {
    let hues = sh.screen.hues.borrow();
    let (theme, master) = hues.theme()?;
    let part = project.part(project.find_clip(clip)?.0)?;
    part_colour(project, part, theme, Some(master)).map(str::to_owned)
}

/// Make the shades of each color of `found`, and give their highlight
/// groups by the key of the color.
fn shades(sh: &Shared, found: &[(Id, String)]) -> Shades {
    let (mut hues, mut highlights) = (sh.screen.hues.borrow_mut(), sh.screen.highlights.borrow_mut());
    let made: HashSet<&str> = found.iter().filter(|(_, colour)| hues.make(colour, &mut highlights)).map(|(_, colour)| colour.as_str()).collect();
    found.iter().filter(|(_, colour)| made.contains(colour.as_str())).filter_map(|(clip, colour)| Some((*clip, hue_groups(colour)?))).collect()
}

/// Make the shades of each color of `found`, and give the highlight group
/// of the shade `body` of each, by the key of the color. A window shows
/// the notes of other parts only in that shade.
fn bodies(sh: &Shared, found: &[(Id, String)]) -> FxHashMap<Id, Rc<str>> {
    let (mut hues, mut highlights) = (sh.screen.hues.borrow_mut(), sh.screen.highlights.borrow_mut());
    found.iter().filter(|(_, colour)| hues.make(colour, &mut highlights)).filter_map(|(id, colour)| Some((*id, Rc::from(shade_group(colour, "body")?)))).collect()
}

/// Draw on `over`, the cells of the grid, what goes over the notes, in
/// the order of the view: the note under the cursor, the lines of pitch,
/// then the ranges and the cells of the cursor.
fn draw_over(over: &mut paw_scene::cells::Cells, paint: &RollPaint, grid: &RollGrid, notes: &[PlacedNote], look: &RollLook, styles: &dyn Fn(&str) -> crate::grid::Style) {
    cursor_note_over(over, paint, notes, look, styles);
    for line in &paint.lines {
        grid.pitch_line(over, line, look, styles(&line.style));
    }
    cursor_over(over, paint, styles);
}

/// Draw the note under the cursor of `paint` on `over`, the cells of its
/// grid, in `NoteCursor` as the view draws it, and the notes that it
/// covers over it again.
fn cursor_note_over(over: &mut paw_scene::cells::Cells, paint: &RollPaint, notes: &[PlacedNote], look: &RollLook, styles: &dyn Fn(&str) -> crate::grid::Style) {
    let all = over.rect();
    let cursor = &paint.cursor;
    if let Some(key) = cursor.note {
        let per = paint.per.max(1);
        for (at, note) in notes.iter().enumerate().filter(|(_, note)| note.clip == key.clip && note.place == key.place) {
            draw_note(over, all, note, per, look, styles("NoteCursor"));
            let under = Rect { x: note.x, y: note.y, w: note.w, h: per };
            for later in notes[at + 1..].iter().filter(|later| overlaps(&under, &Rect { x: later.x, y: later.y, w: later.w, h: per })) {
                draw_note(over, all, later, per, look, styles(&later.style));
            }
        }
    }
}

/// Draw the ranges of visual mode of `paint` on `over`, the cells of its
/// grid, then the cells of the cursor, as the view draws them.
fn cursor_over(over: &mut paw_scene::cells::Cells, paint: &RollPaint, styles: &dyn Fn(&str) -> crate::grid::Style) {
    let all = over.rect();
    let cursor = &paint.cursor;
    for range in &cursor.ranges {
        over.fill(all, Rect { x: range.x, y: range.y, w: range.w, h: range.h }, None, styles(&range.style));
    }
    if cursor.shown {
        over.fill(all, Rect { x: cursor.x, y: cursor.line, w: cursor.w, h: paint.per }, None, styles(&cursor.style));
    }
}

/// True when the cells of `a` and `b` share a cell.
fn overlaps(a: &Rect, b: &Rect) -> bool {
    let both = a.intersect(b);
    both.w > 0 && both.h > 0
}

/// The playhead of `paint`: a line in the column of the song's beat, from
/// the ruler down the grid, over the clips edited alone, under what the
/// grid `shows` over its rows.
/// In cells, it is also under the ranges of visual mode and the cursor. A
/// live playhead shows over the cursor, and in the colors of the ranges
/// over them, as the view draws each.
fn playhead(paint: &RollPaint, look: &RollLook, (grid, clip): (Rect, Rect), shows: GridShows<'_>, timing: Timing, live: bool) -> Playhead {
    let area = Rect { x: grid.x, y: paint.ruler, w: grid.w, h: grid.y + grid.h - paint.ruler };
    let to_area = |cell: Rect| Rect { y: cell.y + grid.y - paint.ruler, ..cell };
    let cursor = &paint.cursor;
    let ranges: Vec<(Rect, String)> = cursor.ranges.iter().map(|range| (to_area(Rect { x: range.x, y: range.y, w: range.w, h: range.h }), range.style.clone())).collect();
    let shown = cursor.shown.then(|| to_area(Rect { x: cursor.x, y: cursor.line, w: cursor.w, h: paint.per }));
    let behind = shows.behind.iter().map(|note| (note.x, note.y, note.w));
    let notice = shows.notice.into_iter().flat_map(|notice| (notice.y..).take(notice.lines.len())).map(|y| to_area(Rect { x: 0, y, w: grid.w, h: 1 }));
    let notes = shows.notes.iter().map(|note| (note.x, note.y, note.w)).chain(behind).map(|(x, y, w)| to_area(Rect { x, y, w, h: paint.per })).chain(notice);
    let (under, tint) = if live { (notes.collect(), ranges) } else { (notes.chain(ranges.into_iter().map(|(cell, _)| cell)).chain(shown).collect(), Vec::new()) };
    let rows = vec![Crossed { y: 1, h: area.h - 1, covered: Vec::new(), names: Vec::new(), curve: false }];
    let (from, bounds) = (paint.start + paint.scroll, Some((paint.start + paint.lo, paint.start + paint.hi)));
    Playhead { area, clip, from, per: paint.zoom, jumps: Vec::new(), rows, labels: Vec::new(), glyph: look.playhead, cap: look.cap, follow: false, timing, bounds, under, tint }
}

/// Where the cursor is after a move of the cursor alone
/// (`paw.api.roll_moved`), as the fields of [`RollPaint`], and what each
/// lane of a kind of Lua shows of the cursor now.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "RollMoved")]
pub(crate) struct RollMoved {
    cursor: RollCursorAt,
    #[serde(default)]
    sounding: Vec<u8>,
    #[serde(default)]
    lanes: Vec<LaneMoved>,
}

/// What the lane at the place `lane` of `RollPaint.lanes` (from 1) shows of
/// the cursor after a move.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "RollLaneMoved")]
pub(crate) struct LaneMoved {
    lane: usize,
    #[serde(default)]
    here: Option<LaneHere>,
}

/// Draw the window `window` of the roll that the last whole frame drew
/// again, with the cursor `moved`.
fn paint_moved(sh: &Shared, window: WindowId, moved: RollMoved) -> RollPainted {
    let Some(kept) = sh.screen.kept_roll.borrow_mut().remove(&window) else {
        return RollPainted::declined("the last whole frame did not paint the window");
    };
    let mut paint = Rc::unwrap_or_clone(kept);
    (paint.cursor, paint.sounding) = (moved.cursor, moved.sounding);
    for LaneMoved { lane, here } in moved.lanes {
        let Some(shown) = lane.checked_sub(1).and_then(|at| paint.lanes.get_mut(at)) else {
            return RollPainted::declined("a move of a lane that the window does not show");
        };
        shown.here = here;
    }
    let painted = paint_roll(sh, &paint, Overlays::Kept);
    if painted.declined.is_none() {
        sh.screen.kept_roll.borrow_mut().insert(window, Rc::new(paint));
    }
    painted
}

functions! {
    /// Draw the keys, the grid and the notes of a window of the piano roll
    /// from its rows of pitch, its description and the model, with the
    /// ranges of visual mode and the cursor over them, and the playhead.
    /// The playhead is a live part of the screen when `live`. Gives the
    /// notes that it drew, for the hits of the view, how many live parts
    /// paw added, and the lanes of a kind that it doesn't know
    /// (`lanes_left`), which the view draws in their places. When the
    /// window shows something else that the painter does not draw, it
    /// draws nothing and says why (`declined`): then the view draws the
    /// whole window.
    fn roll_paint(_, sh, window: Data<RollPaint>, live: bool) -> RollPainted {
        let paint = window.0;
        let painted = paint_roll(&sh, &paint, if live { Overlays::Live } else { Overlays::Cells });
        let mut kept = sh.screen.kept_roll.borrow_mut();
        if live && painted.declined.is_none() {
            kept.insert(paint.window, Rc::new(paint));
        } else {
            kept.remove(&paint.window);
        }
        Ok(painted)
    }
    /// Draw the window `window` of the piano roll that the last whole frame
    /// drew again, with the cursor `moved` (a move of the cursor alone).
    fn roll_moved(_, sh, window: WindowId, moved: Data<RollMoved>) -> RollPainted {
        Ok(paint_moved(&sh, window, moved.0))
    }
    /// What the modifier stacks of the MIDI clip `id` play in the beats
    /// from `from` to `to` of the clip, beside its ink, as the look `look`
    /// of the roll shows it: the notes of what plays that the look shows
    /// (`ghosts`), the ids of the ink notes that play no note (`dropped`),
    /// and the notes that play at another start or velocity than their ink
    /// note, or that an entry made (`velocities`). `ink` is the number of
    /// entries of the stack that the roll edits as its notes.
    fn clip_plays(_, sh, id: Id, ask: Data<PlaysAsk>) -> Plays {
        sh.session.borrow().roll_plays(id, ask.0).lua()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_whose_stacks_cannot_be_read_gives_the_reason() {
        let (session, id) = crate::session::played::tests::with_notes(serde_json::json!([]), serde_json::json!([]));
        let rect = serde_json::json!({ "x": 0, "y": 0, "w": 8, "h": 4 });
        let cursor = serde_json::json!({ "pitch": 60, "line": 0, "x": 0, "w": 1, "style": "RollCursor" });
        let paint = |clip: Id, stack: Option<&str>| -> RollPaint {
            serde_json::from_value(serde_json::json!({
                "window": 1, "grid": rect, "keys": 4, "ruler": 0, "clip": rect, "per": 1, "zoom": 2.0, "scroll": 0.0,
                "start": 0.0, "lo": 0.0, "hi": 4.0, "top": 60, "rows": 4, "cursor": cursor,
                "portions": [{ "clip": clip, "offset": 0.0 }], "stack": stack,
            }))
            .expect("a window")
        };
        let mut painter = RollPainter::default();
        assert!(plays_of(&session, &mut painter, &paint(id, Some("played")), 4.0).is_ok_and(|plays| plays.contains_key(&id)), "a clip that is there");
        assert!(plays_of(&session, &mut painter, &paint(id + 99, None), 4.0).is_ok_and(|plays| plays.is_empty()), "no stack shown: nothing is read");
        let Err(reason) = plays_of(&session, &mut painter, &paint(id + 99, Some("played")), 4.0) else { panic!("a clip that is not there plays") };
        assert_eq!(reason, format!("what the stacks play cannot be read: no clip {}", id + 99));
    }

    #[test]
    fn a_window_reads_what_the_stacks_play_again_only_when_it_changed() {
        let notes = serde_json::json!([{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100, "id": 1 }]);
        let stack = serde_json::json!([{ "kind": "velocity", "params": { "add": 20 } }, { "kind": "chance", "params": { "percent": 100 } }]);
        let (mut session, id) = crate::session::played::tests::with_notes(notes, stack);
        let rect = serde_json::json!({ "x": 0, "y": 0, "w": 8, "h": 4 });
        let cursor = serde_json::json!({ "pitch": 60, "line": 0, "x": 0, "w": 1, "style": "RollCursor" });
        let paint = |scroll: f64| -> RollPaint {
            serde_json::from_value(serde_json::json!({
                "window": 1, "grid": rect, "keys": 4, "ruler": 0, "clip": rect, "per": 1, "zoom": 2.0, "scroll": scroll,
                "start": 0.0, "lo": 0.0, "hi": 4.0, "top": 60, "rows": 4, "cursor": cursor,
                "portions": [{ "clip": id, "offset": 0.0 }], "stack": "played",
            }))
            .expect("a window")
        };
        let mut painter = RollPainter::default();
        let first = plays_of(&session, &mut painter, &paint(0.0), 4.0).expect("plays")[&id].clone();
        let again = plays_of(&session, &mut painter, &paint(0.0), 4.0).expect("plays")[&id].clone();
        assert!(Rc::ptr_eq(&first, &again), "the same window and clip: the plays that it kept");
        let scrolled = plays_of(&session, &mut painter, &paint(1.0), 4.0).expect("plays")[&id].clone();
        assert!(!Rc::ptr_eq(&first, &scrolled), "another stretch of beats: read again");
        assert_eq!((first.ghosts.len(), scrolled.ghosts.len()), (1, 0), "the note ends before the second stretch");
        session.doc.clip_note_add(id, serde_json::from_value(serde_json::json!({ "start": 2.0, "length": 1.0, "pitch": 62, "velocity": 90, "id": 9 })).expect("a note")).expect("a note");
        session.flush();
        let edited = plays_of(&session, &mut painter, &paint(1.0), 4.0).expect("plays")[&id].clone();
        assert!(!Rc::ptr_eq(&scrolled, &edited), "an edit of the notes: read again");
        assert_eq!(edited.ghosts.len(), 1, "the new note plays");
    }

    #[test]
    fn a_lane_of_a_clip_whose_moves_cannot_be_read_gives_the_reason() {
        let lane = |kind: &str| -> LanePaint {
            serde_json::from_value(serde_json::json!({ "kind": kind, "number": 1, "place": { "x": 0, "y": 0, "w": 1, "h": 1 }, "name": "" })).unwrap()
        };
        let doc = Document::default();
        let shows = [("velocity", LaneShows::Velocity), ("cc", LaneShows::Control(Controller::Cc(1))), ("program", LaneShows::Program), ("phonemes", LaneShows::Described)];
        for (kind, shows) in shows {
            let got = lane_data(&doc, 99, &lane(kind), shows).err();
            assert_eq!(got, Some("a clip whose moves cannot be read"), "the lane of {kind} of a clip that is not there");
        }
    }
}
