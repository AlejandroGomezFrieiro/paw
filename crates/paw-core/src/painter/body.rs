//! The timeline of the row of a part, as `part_lane` of
//! `runtime/lua/paw/views/arrange.tl` draws it in a window with no time
//! fold: its ground with the loop and the lines of the bars, its clips,
//! and the edges of the scope of the window over them.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use paw_scene::cells::{Cells, Rect};
use paw_scene::props::Jump;
use rustc_hash::FxHasher;

use super::canvas::{Area, Canvas};
use super::clip::{self, ClipBox, Content, EPS, Repeat, Timed};
use super::rows::CurveGlyphs;
use super::time::TimeAxis;
use super::{Decline, KEEP, Look, Place, RowPainter, Sources, colour_of, group, hue, nest};
use crate::cast;
use crate::model::modifiers::{Builtin, ModImpl};
use crate::model::{Clip, ClipContent, ControlKind, Id, Lane, Part, Target, Timebase};
use crate::rows::InPlace;
use crate::rows::WindowTime;
use crate::session::{Session, general_number};
use crate::view_state::WindowId;

/// The place of a clip in the set of visual mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Member {
    Member,
    /// The first of a set of more than one.
    Primary,
}

/// The row of a part that a window shows: the window, the part, its
/// lines, whether the cursor is on the part or a row of its lanes, and
/// the blocks of the return row that shows the part in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BodyRow<'a> {
    pub window: WindowId,
    pub part: Id,
    pub height: u16,
    pub selected: bool,
    /// The curve lanes of the part are rows of the window.
    pub lanes_open: bool,
    /// The part is a group that the window folds into its row.
    pub folded: bool,
    /// The blocks of the return row that shows the part in place, in
    /// order of time: empty for a part in its own place.
    pub blocks: &'a [InPlace],
}

/// What the rows of one window share: the time axis and the columns of
/// the timeline, the lines of the bars and the beats there, the loop and
/// the scope of the window, the clip of the cursor, the clips of the set
/// of visual mode, whether a take is being made, and whether the terminal
/// shows pixels.
pub(crate) struct Timeline<'a> {
    pub axis: TimeAxis<'a>,
    pub width: u16,
    pub lines: &'a [(f64, bool)],
    pub looped: Option<(f64, f64)>,
    pub scope: Option<(f64, f64)>,
    pub cursor_clip: Option<Id>,
    pub chosen: &'a HashMap<Id, Member>,
    pub recording: bool,
    pub pixels: bool,
    /// How the window counts time: the take lanes read the sound of their
    /// takes in its seconds.
    pub time: WindowTime,
    /// How the curves of the window are drawn.
    pub curve: CurveGlyphs,
    /// The letter of each kind of subproject that an extension defines.
    pub letters: &'a HashMap<String, String>,
}

impl Timeline<'_> {
    /// A hash of what the ground of each row shows besides the left edge
    /// and the zoom: the lines, the loop, the scope and the time folds.
    fn ground(&self) -> u64 {
        let mut hash = FxHasher::default();
        for (beat, bar) in self.lines {
            beat.to_bits().hash(&mut hash);
            bar.hash(&mut hash);
        }
        for (from, to) in [self.looped, self.scope].into_iter().flatten() {
            (from.to_bits(), to.to_bits()).hash(&mut hash);
        }
        (self.looped.is_some(), self.scope.is_some()).hash(&mut hash);
        for &Jump(from, to, width) in self.axis.folds() {
            (from.to_bits(), to.to_bits(), width.to_bits()).hash(&mut hash);
        }
        hash.finish()
    }
}

/// What a row shows of a clip besides the clip itself. Its link is in the
/// clip: a link keeps its notes while a clip names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marks {
    /// The clip file of a MIDI clip is not there.
    offline: bool,
    chosen: Option<Member>,
    cursor: bool,
}

/// A clip of a kept row, and how the row showed it.
#[derive(Clone, Debug)]
struct Shown {
    clip: Arc<Clip>,
    marks: Marks,
    /// What a block shows of its subproject.
    nest: Option<nest::Shown>,
}

impl PartialEq for Shown {
    /// The project changes a clip through `Arc::make_mut`, which makes a
    /// new `Arc`, and the kept `Arc` keeps its address from being used
    /// again: the same `Arc` is the same clip.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.clip, &other.clip) && self.marks == other.marks && self.nest == other.nest
    }
}

/// How a timeline shows the waveforms of its audio.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Waves {
    Cells,
    Pictures,
}

/// Whether the part sounds in the mix. The clips of a silent part are
/// faint: it is muted, or a solo elsewhere leaves it quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Sounds,
    Silent,
}

/// What the cells of the timeline of a row were drawn from.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stamp {
    part: u64,
    /// Goes up also when a part moves, which changes the number and the
    /// color of each part after it.
    song: u64,
    look: u64,
    /// The color of the part as the row draws it: its own color, or the
    /// color of a group above it, which no revision of the part follows.
    colour: String,
    full_colour: bool,
    left: f64,
    zoom: f64,
    ground: u64,
    clips: Vec<Shown>,
    /// No clip reads a file: what the row shows of each clip is in the
    /// clip. A row with a sound reads the sound each time.
    keeps: bool,
    /// What the row of a group shows of the parts inside it
    /// (`group::stamp`), and whether it is folded.
    group: Option<(u64, bool)>,
    /// The blocks that show the part in place: from, to and shift.
    blocks: Vec<(f64, f64, f64)>,
    /// The curve lanes of the part are rows of the window, which hides
    /// the curve on the row of the part.
    lanes_open: bool,
    /// How the curves are drawn.
    curve: CurveGlyphs,
    heard: Heard,
    /// Whether the waveforms are cells or pictures under the cells.
    waves: Waves,
}

impl Stamp {
    fn same(&self, other: &Stamp) -> bool {
        self.keeps && self == other
    }
}

/// Whether the row shows of `clip` what a file holds or the tempo bends:
/// a sound, a warp marker.
fn reads_file(clip: &Clip) -> bool {
    !matches!(clip.content, ClipContent::Midi { .. } | ClipContent::Nest { .. }) || !clip.warp.is_empty()
}
/// Whether the painter can draw `clip`.
///
/// # Errors
///
/// It is of a kind that a look of Lua draws, or a modifier of an
/// extension names it.
fn check(clip: &Clip, session: &Session) -> Result<(), Decline> {
    match &clip.content {
        ClipContent::Midi { .. } | ClipContent::Audio { .. } | ClipContent::Nest { .. } => {}
        ClipContent::Custom(_) => return Err(Decline::ClipKind),
    }
    stack_label(clip, session).map(|_| ())
}

/// The modifiers that are on and that a title names one by one; more
/// show as their count (`LABEL_ENTRIES` of `paw.modifiers`).
const LABEL_ENTRIES: usize = 3;

/// The modifiers of `clip` that are on, in a few words after its name
/// (`paw.modifiers.label`): `+3 v-10`, or `ƒ4` for more than
/// [`LABEL_ENTRIES`]. A built-in entry whose values do not read shows `?`.
///
/// # Errors
///
/// A kind of an extension names an entry: its words come from Lua.
fn stack_label(clip: &Clip, session: &Session) -> Result<Option<String>, Decline> {
    let on: Vec<_> = clip.stack.0.iter().filter(|m| !m.off).collect();
    if on.is_empty() {
        return Ok(None);
    }
    if on.len() > LABEL_ENTRIES {
        return Ok(Some(format!("ƒ{}", on.len())));
    }
    let words = on.iter().map(|m| match session.doc.kinds.modifiers.get(&m.kind) {
        Some(ModImpl::Builtin(which)) => Ok(Builtin::read(*which, &m.params).map_or_else(|_| "?".to_owned(), |builtin| builtin.short())),
        _ => Err(Decline::Modifiers),
    });
    Ok(Some(words.collect::<Result<Vec<_>, _>>()?.join(" ")))
}

/// The volume lanes whose curve the timeline of `part` draws over its
/// empty cells: on the row of the cursor's part, two lines tall at least,
/// each lane of the volume with points, when its lanes are not rows of the
/// window.
fn drawn_curves<'a>(part: &'a Part, row: &BodyRow<'_>) -> impl Iterator<Item = &'a Arc<Lane>> {
    let shown = row.selected && !row.lanes_open && row.height >= 2;
    part.curve_lanes().filter(move |lane| shown && !lane.points.is_empty() && part.lane_target(lane.id) == Some(Target::Volume))
}

/// The cells of the timeline of a row, the columns from and up to which
/// each clip in view is (the playhead shades its column there), and the
/// columns of the names of the takes of a take lane (the playhead keeps
/// their letters).
#[derive(Debug)]
pub(crate) struct BodyCells {
    pub cells: Cells,
    pub covered: Vec<(i32, i32)>,
    pub names: Vec<(i32, i32)>,
    /// Each piece of a clip that the row draws: the clip, and the columns
    /// from and up to which the piece is. Marks on a clip go there.
    pub clips: Vec<(Id, (i32, i32))>,
    /// The waveforms that the view draws in pixels under the cells, where
    /// the terminal shows pixels: the cells of their bodies stay blank.
    pub pictures: Vec<Picture>,
}

/// A waveform that the view draws in pixels under the body of a box
/// (`waveform` of `paw.views.clip_looks`): the clip, the take of a take
/// lane, the first column of the box and its width, how far into its first
/// cell the clip begins, the color of its part, and whether it is faint (a
/// clip that is muted, or a take that does not play).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Picture {
    pub clip: Id,
    pub take: Option<usize>,
    pub x: i32,
    pub w: i32,
    pub phase: f64,
    pub colour: String,
    pub faint: bool,
}

impl RowPainter {
    /// The cells of the timeline of `row`: the kept cells when what the
    /// row shows is the same, else new cells.
    ///
    /// # Errors
    ///
    /// The row shows what the painter cannot draw.
    pub(crate) fn body(&mut self, row: BodyRow, timeline: &Timeline, session: &mut Session, sources: &Sources) -> Result<Rc<BodyCells>, Decline> {
        let stamp = stamp(&row, timeline, session, sources)?;
        let place = Place { window: row.window, part: row.part, width: timeline.width, height: row.height, selected: row.selected };
        if self.bodies.len() >= KEEP && !self.bodies.contains_key(&place) {
            self.bodies.clear();
        }
        match self.bodies.entry(place) {
            Entry::Occupied(kept) if kept.get().0.same(&stamp) => Ok(Rc::clone(&kept.get().1)),
            entry => {
                let cells = Rc::new(draw(&row, timeline, session, sources));
                self.bodies_drawn += 1;
                entry.insert_entry((stamp, Rc::clone(&cells)));
                Ok(cells)
            }
        }
    }
}

/// What the timeline of `row` is drawn from.
///
/// # Errors
///
/// The row shows what the painter cannot draw.
fn stamp(row: &BodyRow<'_>, timeline: &Timeline, session: &Session, sources: &Sources) -> Result<Stamp, Decline> {
    let project = &session.doc.project;
    let part = project.part(row.part).ok_or(Decline::NoPart)?;
    let colour = colour_of(session, part, sources)?.to_owned();
    let grouped = super::is_group(part);
    let group_sound = grouped && row.folded && group::check(project, row.part, timeline, sources.look, row.height)?;
    if timeline.recording && part.armed() {
        return Err(Decline::Recording);
    }
    let mut clips = Vec::new();
    for in_view in in_blocks(part, timeline, row.blocks) {
        let clip = in_view.clip;
        check(clip, session)?;
        let shown = (reads_file(clip) || clip.source.is_some()).then(|| session.clip_shown(clip, row.part));
        if shown.as_ref().is_some_and(|shown| shown.stretching) {
            return Err(Decline::Stretching);
        }
        let marks = Marks {
            offline: shown.is_some_and(|shown| shown.offline),
            chosen: timeline.chosen.get(&clip.id).copied(),
            cursor: timeline.cursor_clip == Some(clip.id),
        };
        clips.push(Shown { clip: Arc::clone(clip), marks, nest: nest::shown(project, clip, in_view.start(), timeline, sources) });
    }
    let revisions = &session.doc.revisions;
    Ok(Stamp {
        part: revisions.of(row.part),
        song: revisions.song(),
        look: sources.look_revision,
        colour,
        full_colour: sources.full_colour,
        left: timeline.axis.left(),
        zoom: timeline.axis.zoom(),
        ground: timeline.ground(),
        keeps: !group_sound && !clips.iter().any(|shown| reads_file(&shown.clip)),
        clips,
        group: grouped.then(|| (group::stamp(session, row.part), row.folded)),
        blocks: row.blocks.iter().map(|block| (block.from, block.to, block.shift)).collect(),
        lanes_open: row.lanes_open,
        curve: timeline.curve,
        heard: if session.silent(row.part) { Heard::Silent } else { Heard::Sounds },
        waves: if timeline.pixels { Waves::Pictures } else { Waves::Cells },
    })
}

/// The clips of `part` that the timeline shows, and a column more each
/// side, in the order of their starts (`clip_list`).
pub(super) fn in_view<'a>(part: &'a Part, timeline: &Timeline) -> Vec<&'a Arc<Clip>> {
    let axis = timeline.axis;
    let cell = axis.beats(1.0);
    let span = (axis.left() - cell, axis.beat_of(f64::from(timeline.width)) + cell);
    Session::clips_in(part, Some(span))
}

/// A piece of a clip that the time folds leave (`unfolded` of the axis):
/// its beats on the row, and whether the clip is cut there, which it is
/// when the folds leave more than one piece of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Piece {
    pub from: f64,
    pub to: f64,
    pub cut: bool,
}

/// A clip that a row shows, and where: `shift` beats later than in its
/// part, cut to the beats of `block` of a return row that shows its part
/// in place, and in a window with time folds the piece of it that the
/// row draws.
#[derive(Clone, Copy)]
pub(super) struct InView<'a> {
    pub clip: &'a Arc<Clip>,
    pub shift: f64,
    pub block: Option<(f64, f64)>,
    pub piece: Option<Piece>,
}

impl InView<'_> {
    /// The beat where the row shows the clip start.
    fn start(&self) -> f64 {
        self.clip.start + self.shift
    }

    /// Where the box of the clip starts in the beats of the view: where the
    /// clip would start were the stretch of its piece not folded.
    fn place(&self, axis: TimeAxis<'_>) -> f64 {
        match self.piece {
            Some(piece) => axis.view(piece.from) - (piece.from - self.start()),
            None => axis.view(self.start()),
        }
    }

    /// The beats where the row cuts the clip: the block, the scope and the
    /// piece, where each is.
    fn span(&self, scope: Option<(f64, f64)>) -> Option<(f64, f64)> {
        let piece = self.piece.filter(|piece| piece.cut).map(|piece| (piece.from, piece.to));
        [self.block, scope, piece].into_iter().flatten().reduce(|(a, b), (from, to)| (a.max(from), b.min(to)))
    }

    /// The pieces of the clip that `axis` leaves, each one an `InView`:
    /// the whole clip when the axis has no time fold, none when a fold
    /// holds all of it.
    fn pieces(self, axis: TimeAxis<'_>) -> Vec<Self> {
        if axis.folds().is_empty() {
            return vec![self];
        }
        let start = self.start();
        let stretches = axis.unfolded(start, start + self.clip.length);
        let cut = stretches.len() > 1;
        stretches.into_iter().map(|(from, to)| InView { piece: Some(Piece { from, to, cut }), ..self }).collect()
    }

    /// The columns of the timeline that the piece takes: its first, and the
    /// one after its last.
    fn columns(&self, axis: TimeAxis<'_>) -> (i32, i32) {
        let (from, to) = self.piece.map_or((self.start(), self.start() + self.clip.length), |piece| (piece.from, piece.to));
        let first = axis.x_of(from);
        (first, (first + 1).max(axis.x_of(to)))
    }
}

/// The clips that the row of `part` shows: those in view, or for a part in
/// place the clips that each block of `blocks` plays, in each block where
/// it plays them, and none outside the blocks.
fn in_blocks<'a>(part: &'a Part, timeline: &Timeline, blocks: &[InPlace]) -> Vec<InView<'a>> {
    let axis = timeline.axis;
    if blocks.is_empty() {
        return in_view(part, timeline).into_iter().flat_map(|clip| InView { clip, shift: 0.0, block: None, piece: None }.pieces(axis)).collect();
    }
    let cell = axis.beats(1.0);
    let (first, last) = (axis.left() - cell, axis.beat_of(f64::from(timeline.width)) + cell);
    let mut out = Vec::new();
    for block in blocks {
        let (from, to) = (first.max(block.from), last.min(block.to));
        if to > from {
            let shown = Session::clips_in(part, Some((from - block.shift, to - block.shift)));
            out.extend(shown.into_iter().flat_map(|clip| InView { clip, shift: block.shift, block: Some((block.from, block.to)), piece: None }.pieces(axis)));
        }
    }
    out
}

/// A clip as the body draws it: its box, the clip whose sound it shows,
/// its first column and the column after it, and its id.
type Boxed = (ClipBox, Option<Id>, (i32, i32), Id);

/// The cells of the timeline of `row`, which `stamp` found that the
/// painter can draw.
fn draw(row: &BodyRow<'_>, timeline: &Timeline, session: &mut Session, sources: &Sources) -> BodyCells {
    let height = i32::from(row.height);
    let look = sources.look;
    let mut cells = Cells::new(timeline.width, row.height);
    let (mut boxes, colour) = {
        let session = &*session;
        let project = &session.doc.project;
        let part = project.part(row.part).expect("a part that `stamp` found");
        let colour = look.colour(project, part).to_owned();
        let boxes: Vec<Boxed> = in_blocks(part, timeline, row.blocks)
            .into_iter()
            .filter_map(|shown| {
                let id = shown.clip.id;
                clip_box(session, part.id(), shown, &colour, timeline, sources, height).map(|(clip_box, sound, columns)| (clip_box, sound, columns, id))
            })
            .collect();
        (boxes, colour)
    };
    let sounds = row.folded.then(|| group::sounds(session, row.part, timeline, look, row.height));
    let mut pictures = Vec::new();
    for (clip_box, sound, _, _) in &mut boxes {
        if let Some(id) = sound {
            if timeline.pixels {
                let faint = session.silent(row.part) || session.doc.project.clip(*id).is_some_and(|clip| clip.muted);
                pictures.push(Picture { clip: *id, take: None, x: clip_box.x, w: clip_box.w, phase: clip_box.phase, colour: colour.clone(), faint });
                continue;
            }
            let columns = f64::from(clip_box.w);
            let (from, to) = (timeline.axis.beats(-clip_box.phase), timeline.axis.beats(columns - clip_box.phase));
            let n = cast::count(clip_box.w) * 2;
            clip_box.content = Content::Wave(session.clip_peaks(*id, n, Some(from), Some(to)).unwrap_or_default());
        }
    }
    let lane = if row.selected { hue("lane_sel", &colour) } else { "Lane".to_owned() };
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    if row.blocks.is_empty() {
        ground(&mut canvas, area, timeline, timeline.looped, look, &lane);
    } else {
        nest::ground(&mut canvas, area, timeline, row.blocks, look, &lane);
    }
    for (clip_box, _, _, _) in &boxes {
        clip_box.paint(&mut canvas, area, look);
    }
    nest::edges(&mut canvas, area, timeline, row.blocks, look);
    let covered: Vec<(i32, i32)> = boxes.iter().map(|&(_, _, columns, _)| columns).collect();
    let project = &session.doc.project;
    if let Some(part) = project.part(row.part) {
        for lane in drawn_curves(part, row) {
            volume_curve(&mut canvas, area.sub(0, 1, area.w, height - 1), lane, &covered, timeline, look);
        }
    }
    if project.part(row.part).is_some_and(|part| super::is_group(part)) {
        group::paint(&mut canvas, area, project, row.part, sounds.as_ref(), timeline, look);
    }
    scope_edges(&mut canvas, area, timeline, look);
    let clips = boxes.iter().map(|&(_, _, columns, id)| (id, columns)).collect();
    BodyCells { cells, covered, names: Vec::new(), clips, pictures }
}

/// The volume curve of `lane` over the lines of `area`, as a part's row
/// draws it on the cursor's part: none over the columns of `covered`,
/// where the clips are, and no mark on its points.
fn volume_curve(canvas: &mut Canvas, area: Area, lane: &Lane, covered: &[(i32, i32)], timeline: &Timeline, look: &Look) {
    let played = lane.played();
    let empty = |column: i32| !covered.iter().any(|&(from, to)| (from..to).contains(&column));
    let values: Vec<Option<f64>> = (0..2 * i32::from(timeline.width))
        .map(|i| {
            let beat = timeline.axis.beat_of((f64::from(i) + 0.5) / 2.0);
            empty(i / 2).then(|| paw_types::automation::value_at(&played, beat)).flatten().map(|db| (db + 60.0) / 66.0)
        })
        .collect();
    let style = if lane.enabled { "Automation" } else { "Faint" };
    super::rows::curve(canvas, area, area.clip.h, &values, timeline.curve, look, style);
}

/// The first column of `clip` on the timeline and its columns: none for a
/// clip out of view.
pub(super) fn columns(timeline: &Timeline, clip: &Clip) -> Option<(i32, i32)> {
    columns_at(timeline, clip.start, clip.length)
}

/// The first column and the columns of a clip from `start` for `length`
/// beats: none out of view.
fn columns_at(timeline: &Timeline, start: f64, length: f64) -> Option<(i32, i32)> {
    let axis = timeline.axis;
    let (x, w) = axis.along(start, length);
    let end = (x + 1).max(axis.x_of(start + length));
    (x < i32::from(timeline.width) && end > 0).then_some((x, w))
}

/// Where the scope of the window cuts `clip`, in beats from its start:
/// at its start and at its end, none where it does not cut.
pub(super) fn scope_cuts(clip: &Clip, timeline: &Timeline) -> (Option<f64>, Option<f64>) {
    cuts(clip.start, clip.length, timeline.scope)
}

/// Where the beats from `from` to `to` cut a clip from `start` for
/// `length` beats, in beats from its start: at its start and at its end.
fn cuts(start: f64, length: f64, span: Option<(f64, f64)>) -> (Option<f64>, Option<f64>) {
    let cut = |at: f64| (start < at - EPS && start + length > at + EPS).then_some(at - start);
    span.map_or((None, None), |(from, to)| (cut(from), cut(to)))
}

/// Where the scope of the window, the block of `shown` and the time folds
/// cut its clip.
fn cuts_in_view(shown: InView, timeline: &Timeline) -> (Option<f64>, Option<f64>) {
    cuts(shown.start(), shown.clip.length, shown.span(timeline.scope))
}

/// The ground of a row (the role `beats`) in the style `lane`: the loop
/// `looped` shaded, a line on each bar, and on each beat from four columns a beat.
pub(super) fn ground(canvas: &mut Canvas, area: Area, timeline: &Timeline, looped: Option<(f64, f64)>, look: &Look, lane: &str) {
    let (axis, h) = (timeline.axis, area.clip.h);
    canvas.fill(area, 0, 0, area.w, h, lane);
    if let Some((from, to)) = looped {
        let (x0, x1) = (axis.x_of(from).max(0), axis.x_of(to).min(area.w));
        if x1 > x0 {
            canvas.paint(area, Rect { x: x0, y: 0, w: x1 - x0, h }, None, "LaneLoop");
        }
    }
    let beats = axis.zoom() >= 4.0;
    for &(beat, bar) in timeline.lines {
        let line = Rect { x: axis.x_of(beat), y: 0, w: 1, h };
        if bar {
            canvas.paint(area, line, look.bar.chars().next(), "LaneBar");
        } else if beats {
            canvas.paint(area, line, look.beat.chars().next(), "LaneBeat");
        }
    }
}

/// Outside the scope of the window: the cells before it shaded, those
/// after it blank, and a line where it ends.
pub(super) fn scope_edges(canvas: &mut Canvas, area: Area, timeline: &Timeline, look: &Look) {
    let Some((from, to)) = timeline.scope else {
        return;
    };
    let (axis, h) = (timeline.axis, area.clip.h);
    let a = axis.x_of(from).max(0);
    if a > 0 {
        canvas.paint(area, Rect { x: 0, y: 0, w: a, h }, None, "ScopeOutside");
    }
    let b = axis.x_of(to);
    if b >= area.w {
        return;
    }
    let b = b.max(0);
    canvas.fill(area, b, 0, area.w - b, h, "ScopeOutside");
    canvas.paint(area, Rect { x: b, y: 0, w: 1, h }, look.scope_end.chars().next(), "ScopeEnd");
}

/// The text before the name of a clip that tells how it plays: stretched,
/// shifted in pitch, following the tempo, looped (`paw.stretch.badge`). A
/// clip whose sound is being made again is declined.
fn badge(clip: &Clip, ascii: bool) -> Option<String> {
    let audio = matches!(clip.content, ClipContent::Audio { .. });
    let mut parts = Vec::new();
    if (clip.stretch.0 - 1.0).abs() > EPS {
        parts.push(format!("{}{}", if ascii { "x" } else { "×" }, general_number(clip.stretch.0, 3)));
    }
    if clip.pitch.abs() > EPS {
        let sign = if clip.pitch > 0.0 { "+" } else { "" };
        parts.push(format!("{sign}{}st", general_number(clip.pitch, 3)));
    }
    for (on, text) in [
        (audio && clip.timebase == Some(Timebase::Stretch), if ascii { "bpm" } else { "♩" }),
        (clip.looped, if ascii { "loop" } else { "↻" }),
    ] {
        if on {
            parts.push(text.to_owned());
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// The heights of the controller of `clip` that moves most, as `Timed`
/// moves: none for a clip with no moves.
fn busiest(clip: &Clip) -> Option<Vec<Timed>> {
    let ClipContent::Midi { controls, .. } = &clip.content else {
        return None;
    };
    if controls.is_empty() {
        return None;
    }
    type Name = (u8, u8, Option<u8>);
    let name = |what: &ControlKind| -> Option<(u8, u8)> {
        match what {
            ControlKind::Cc { number } => Some((0, *number)),
            ControlKind::Bend => Some((1, 0)),
            ControlKind::Pressure => Some((2, 0)),
            ControlKind::Registered { index, .. } => Some((3, *index)),
            ControlKind::Assignable { index, .. } => Some((4, *index)),
            ControlKind::Program { .. } => None,
        }
    };
    let mut by: HashMap<Name, Vec<Timed>> = HashMap::new();
    let mut most: Option<Name> = None;
    for control in controls {
        let Some((kind, number)) = name(&control.what) else {
            continue;
        };
        let key = (kind, number, control.key);
        let value = if kind == 1 { (control.value + 1.0) / 2.0 } else { control.value };
        let count = {
            let list = by.entry(key).or_default();
            list.push(Timed { start: control.start, length: 0.0, value });
            list.len()
        };
        if most.is_none_or(|most| count > by.get(&most).map_or(0, Vec::len)) {
            most = Some(key);
        }
    }
    Some(most.and_then(|most| by.remove(&most)).unwrap_or_default())
}

/// The box of `clip` on the row of `part`, `height` lines tall, with the
/// clip whose sound fills its body and the columns that its piece takes:
/// none for a clip out of view.
fn clip_box(session: &Session, part: Id, shown_at: InView, colour: &str, timeline: &Timeline, sources: &Sources, height: i32) -> Option<(ClipBox, Option<Id>, (i32, i32))> {
    let (look, clip, start) = (sources.look, &**shown_at.clip, shown_at.start());
    let axis = timeline.axis;
    let (first, after) = shown_at.columns(axis);
    if first >= i32::from(timeline.width) || after <= 0 {
        return None;
    }
    let place = shown_at.place(axis);
    let (x, w) = axis.along_view(place, clip.length);
    let phase = axis.phase_of_view(place);
    let shown = session.clip_shown(clip, part);
    let mut label = if shown.offline { format!("offline · {}", clip.name) } else { clip.name.clone() };
    if clip.muted {
        label.insert_str(0, &look.muted);
    }
    if shown.linked {
        label = format!("{label} {}", look.link);
    }
    if let Ok(Some(stack)) = stack_label(clip, session) {
        label = format!("{label} {stack}");
    }
    if let ClipContent::Nest { nest, .. } = clip.content {
        label = nest::block_label(&session.doc.project, nest, &label, timeline, sources);
    }
    if let Some(badge) = badge(clip, look.ascii) {
        label = format!("{badge} {label}");
    }
    let kind = if clip.muted {
        "_off"
    } else if timeline.cursor_clip == Some(clip.id) {
        "_cur"
    } else if session.silent(part) {
        "_off"
    } else {
        ""
    };
    let title_group = match timeline.chosen.get(&clip.id) {
        Some(Member::Primary) => "VisualPrimary".to_owned(),
        Some(Member::Member) => "Visual".to_owned(),
        None => hue(&format!("title{kind}"), colour),
    };
    let repeat = clip.loop_length.map(|length| Repeat { start: clip.loop_start, length }).filter(|_| clip.looped);
    let (cut_in, cut_out) = cuts_in_view(shown_at, timeline);
    let moves = busiest(clip).map(|list| {
        let mut list = clip::sounding(list, repeat, clip.length);
        list.sort_by(|a, b| a.start.total_cmp(&b.start));
        clip::heights(&list, phase, axis.zoom(), clip.length)
    });
    let mut sound = None;
    let content = match &clip.content {
        ClipContent::Midi { notes, .. } if height >= 2 && !notes.is_empty() => {
            let notes = notes.iter().map(|n| Timed { start: n.start, length: n.length, value: f64::from(n.pitch) }).collect();
            Content::Notes(clip::miniroll(&clip::sounding(notes, repeat, clip.length), w, height - 1, phase, axis.zoom(), look))
        }
        ClipContent::Audio { .. } if height >= 2 => {
            sound = Some(clip.id);
            Content::Wave(Vec::new())
        }
        ClipContent::Nest { .. } if height >= 2 => {
            let project = &session.doc.project;
            let notes = nest::pace(project, clip, start, timeline).map_or_else(Vec::new, |pace| nest::notes(project, clip, &pace));
            Content::Notes(clip::miniroll(&notes, w, height - 1, phase, axis.zoom(), look))
        }
        _ => Content::Nothing,
    };
    let clip_box = ClipBox {
        x,
        w,
        phase,
        zoom: axis.zoom(),
        label,
        mark: clip.takes.as_ref().map(|takes| format!("{}/{}", takes.active + 1, takes.list.len())),
        title_group,
        body_group: hue(&format!("body{kind}"), colour),
        repeats: if clip.looped { clip::repeats(repeat, clip.length) } else { Vec::new() },
        warps: shown.warps.iter().map(|beat| beat - start).collect(),
        lost: shown.lost.iter().map(|(from, to)| (from - start, to - start)).collect(),
        moves: moves.unwrap_or_default(),
        cut_in,
        cut_out,
        content,
        frame: matches!(clip.content, ClipContent::Nest { .. }),
    };
    Some((clip_box, sound, (first, after)))
}
