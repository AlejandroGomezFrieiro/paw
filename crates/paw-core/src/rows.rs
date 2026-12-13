//! The row map of each window of the arrange view of each seat: what each
//! row shows, made from the facts of the kernel (ADR 0151). The motions,
//! the operators, the edits of time, the selection and visual mode read
//! it, and Lua reads it through `paw.api.row_map`.
//!
//! A read compares the stamp of the inputs of a map and builds the map
//! again only when it changed: a move, a scroll, a zoom and an edit of a
//! plain part do not change it.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use rustc_hash::FxHasher;
use schemars::JsonSchema;
use serde::Serialize;

use crate::model::graph::Role;
use crate::model::{Clip, ClipContent, Id, MAX_DEPTH, Nest, NestId, NestPlay, Part, Project};
use crate::tempo_api::NestTime;
use paw_types::TempoMap;
use crate::view_state::{Fold, OpenRows, ScopeKind, ScopeLevel, SeatId, WindowFolds, WindowId, group_folded, group_of, parts_of};
use crate::view_state::GROUP_DEPTH;

mod folds;
mod lens;
pub(crate) mod pitch;
#[cfg(test)]
mod tests;

pub(crate) use folds::{BlockFold, TimeFold};
pub(crate) use lens::{InPlace, Lens, WindowTime, lens, no_block, skipped_words, window_seconds};

/// What a row of the arrange view shows of its part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKind {
    /// The part itself.
    Part,
    /// A clip lane of the part, while its lanes are open and it has two or more.
    Source { lane: Id },
    /// A take lane of the part, from 1, while its take lanes show.
    Take { n: u32 },
    /// A curve or state lane of the part, while its lanes are open.
    Lane { lane: Id },
}

/// A row of the arrange view: a part, or a lane under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub part: Id,
    pub kind: RowKind,
}

impl Row {
    fn of(part: Id, kind: RowKind) -> Self {
        Self { part, kind }
    }
}

/// A row as Lua reads it (`paw.lanes.lines`): `{ part }`, `{ part, source }`,
/// `{ part, take }` or `{ part, lane }`.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "MapRow")]
struct RowOut {
    part: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    take: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lane: Option<Id>,
}

impl Serialize for Row {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let mut row = RowOut { part: self.part, source: None, take: None, lane: None };
        match self.kind {
            RowKind::Part => {}
            RowKind::Source { lane } => row.source = Some(lane),
            RowKind::Take { n } => row.take = Some(n),
            RowKind::Lane { lane } => row.lane = Some(lane),
        }
        row.serialize(out)
    }
}

impl JsonSchema for Row {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        RowOut::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        RowOut::json_schema(generator)
    }
}

/// What the arrange view shows in one window of one seat.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct RowMap {
    /// Every row in order: each part drawn, then its clip lanes, its take
    /// lanes and its curve lanes (`paw.lanes.lines`).
    pub rows: Vec<Row>,
    /// The parts drawn, in order: what `j` and `k` move over when no lane
    /// counts (`paw.groups.rows`).
    pub parts: Vec<Id>,
    /// The parts of the scope of the window, in order: what `gg` and `G`
    /// count.
    pub scope_parts: Vec<Id>,
    /// The master, on the row after the last row, when the layout of the
    /// window gives it a row: none in a window too short for it.
    pub master: Option<Id>,
    /// The subproject of the window, none for the song: the automatic
    /// marks of an operator go on it.
    pub nest: Option<Id>,
    /// How the window counts time (`paw.time.window`).
    pub time: WindowTime,
    /// The blocks of the return rows open in place, in order of time for
    /// each part: the window shows the part `shift` beats later in each.
    pub places: Vec<InPlace>,
    /// The closed folds of time, in order of time: the axis of the window
    /// draws each in a few columns, and a motion takes each as one step.
    pub time_folds: Vec<TimeFold>,
    /// The closed block folds: a motion takes each as one step on its
    /// parts, and as one row.
    pub blocks: Vec<BlockFold>,
    /// The places (from 1) of the folds of parts and the blocks that hold
    /// the whole scope of the window: they are open there.
    pub whole: Vec<u32>,
    /// The part whose row stands for each closed fold of parts, and the
    /// place of the fold (from 1).
    pub fold_rows: Vec<FoldRow>,
    /// The time that the scope of the window shows, in beats of the
    /// window (`paw.scope.span`): the cursor stays in it. None for all of
    /// the time.
    #[serde(skip)]
    pub scope: Option<(f64, f64)>,
}

/// The row of a part that stands for a closed fold of parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct FoldRow {
    pub part: Id,
    pub fold: u32,
}

impl RowMap {
    /// The row (from 1) of `part` among the parts drawn: the row after the
    /// last for the master. None when the part is on no row.
    pub(crate) fn part_row(&self, part: Id) -> Option<u32> {
        let index = if self.master == Some(part) { self.parts.len() } else { self.parts.iter().position(|&row| row == part)? };
        u32::try_from(index + 1).ok()
    }

    /// Whether the window shows `part` in the blocks of a return row open
    /// in place.
    pub(crate) fn in_place(&self, part: Id) -> bool {
        self.places.iter().any(|place| place.part == part)
    }

    /// How the window shows `part` at the beat `beat` (`rows::lens`).
    pub(crate) fn lens(&self, project: &Project, part: Id, beat: f64) -> Option<Lens> {
        lens(project, &self.places, part, beat, self.time)
    }

    /// Whether the window has a closed fold of time or a closed block.
    pub(crate) fn folds_time(&self) -> bool {
        !self.time_folds.is_empty() || !self.blocks.is_empty()
    }

    /// Whether the kernel takes only the motions of the cursor in the
    /// window: the window folds time, has a closed block, or shows a scope
    /// with an end in time. Lua takes the operators, the edits, visual mode
    /// and the walks of the jump list there.
    pub(crate) fn moves_only(&self) -> bool {
        self.folds_time() || self.scope.is_some()
    }

    /// Where the cursor on `part` goes when it moves from beat `old` to
    /// beat `new`: over a closed fold of time or a closed block of the
    /// part as one step (`paw.cursor.over`).
    pub(crate) fn over(&self, part: Option<Id>, old: f64, new: f64) -> f64 {
        folds::over(&self.time_folds, &self.blocks, part, old, new)
    }

    /// The part whose row stands for `part` at the beat `beat` in a move
    /// by rows: the first row of the closed block there. None when no
    /// closed block holds the part there, and for the master.
    pub(crate) fn stop(&self, part: Id, beat: f64) -> Option<Id> {
        if self.master == Some(part) {
            return None;
        }
        folds::stop(&self.blocks, &self.parts, part, beat)
    }
}

/// What a row map is made from.
#[derive(Clone, Copy)]
pub(crate) struct Inputs<'a> {
    pub project: &'a Project,
    /// The scope stack of the window, outermost first.
    pub levels: &'a [ScopeLevel],
    pub folds: Option<&'a WindowFolds>,
    pub open: &'a OpenRows,
    /// The layout of the window gives the master a row (`view:layout` of
    /// the arrange view, through `paw.api.row_map_master`).
    pub shows_master: bool,
}

impl Inputs<'_> {
    pub(super) fn folds(&self) -> &[Fold] {
        self.folds.map_or(&[], |folds| &folds.folds)
    }

    /// The innermost subproject of the scope that is still there, and its
    /// place in the levels.
    fn nest_level(&self, below: usize) -> Option<(usize, &ScopeLevel)> {
        let at = self.levels[..below].iter().rposition(|level| level.kind == ScopeKind::Nest && level.valid(self.project))?;
        Some((at, &self.levels[at]))
    }

    /// The subproject that the window shows.
    fn nest(&self) -> Option<Id> {
        self.nest_level(self.levels.len()).and_then(|(_, level)| level.id)
    }

    /// The innermost group of the scope that is still a group: its parts
    /// show inside it, whatever folds the groups above it.
    fn scope_group(&self) -> Option<Id> {
        self.levels.iter().rev().filter(|level| level.kind == ScopeKind::Group && level.valid(self.project)).find_map(|level| level.id)
    }

    fn group_closed(&self, group: Id) -> bool {
        group_folded(self.folds(), group)
    }

    /// Whether a folded group above `part` hides it. Inside the group
    /// `top` of the scope, only the groups inside it count.
    fn hidden(&self, part: Id, top: Option<Id>) -> bool {
        if top == Some(part) {
            return false;
        }
        for at in std::iter::successors(group_of(self.project, part), |&at| group_of(self.project, at)).take(GROUP_DEPTH) {
            if Some(at) == top {
                return false;
            }
            if self.group_closed(at) {
                return true;
            }
        }
        false
    }

    /// The return row `row` shows the parts of `nest` under it when the
    /// window shows the place of the row and the row plays the subproject
    /// whole in a block.
    fn shows_in_place(&self, row: &Part, nest: Id) -> bool {
        shows_place(self.nest(), row) && blocks_of(row, nest).next().is_some()
    }

    /// Whether the window folds time away: a scroll by bars then runs in
    /// Lua.
    fn folds_time(&self) -> bool {
        self.folds.is_some_and(|folds| folds.level.is_some())
            || self.folds().iter().any(|fold| fold.closed == Some(true) && (fold.kind == ScopeKind::Region || (fold.kind == ScopeKind::Range && fold.parts.is_none())))
    }

    /// The song's beat of beat 0 of the innermost subproject level,
    /// through the clips that the levels entered by, from the inside out:
    /// a level whose clip is gone or plays another subproject counts as
    /// the song, with the levels inside it. It reads at most `MAX_DEPTH`
    /// levels, the most that subprojects can be inside each other.
    fn song_offset(&self) -> f64 {
        let mut sum = 0.0;
        let mut below = self.levels.len();
        for _ in 0..MAX_DEPTH {
            let Some((at, level)) = self.nest_level(below) else { break };
            let clip = level.clip.and_then(|clip| self.project.clip(clip));
            match clip.map(|clip| (clip.start, &clip.content)) {
                Some((start, ClipContent::Nest { nest, offset, .. })) if Some(nest.0) == level.id => sum += start - offset,
                _ => break,
            }
            below = at;
        }
        sum
    }

    /// How the window counts time: in the own time of the subproject that
    /// it entered by a block, when the subproject has one; else from the
    /// song's beat where the subproject starts.
    fn time(&self) -> WindowTime {
        let folds = self.folds_time();
        let own = self.nest_level(self.levels.len()).and_then(|(_, level)| level.clip).filter(|&clip| NestTime::of(self.project, clip).is_some());
        match own {
            Some(clip) => WindowTime { clip: Some(clip), origin: 0.0, folds },
            None => WindowTime { clip: None, origin: self.song_offset(), folds },
        }
    }
}

/// Whether a window that shows the subproject `nest` (none: the song)
/// shows the place of `part`: the part is in that subproject.
pub(crate) fn shows_place(nest: Option<Id>, part: &Part) -> bool {
    part.nest.map(|nest| nest.0) == nest
}

/// The blocks on the return row `row` that play the whole of the
/// subproject `nest` (not a stem of one part).
fn blocks_of(row: &Part, nest: Id) -> impl Iterator<Item = &Arc<Clip>> {
    row.clips.iter().filter(move |clip| matches!(clip.content, ClipContent::Nest { nest: of, play: NestPlay::Master, .. } if of.0 == nest))
}

/// The blocks of the return row `row` in which the window shows the part
/// `part` of the subproject `nest`, in order of time.
fn places_of(row: &Part, nest: Id, part: Id) -> impl Iterator<Item = InPlace> {
    let mut places: Vec<InPlace> = blocks_of(row, nest)
        .map(|clip| {
            let offset = match clip.content {
                ClipContent::Nest { offset, .. } => offset,
                _ => 0.0,
            };
            InPlace { part, row: row.id(), from: clip.start, to: clip.start + clip.length, shift: clip.start - offset, clip: clip.id }
        })
        .collect();
    places.sort_by(|a, b| a.from.total_cmp(&b.from));
    places.into_iter()
}

/// The parts drawn in the window, in order, and the blocks of the parts
/// that show in place: the parts of the scope that no folded group hides,
/// each return row open in place with the parts of its subproject under
/// it, the VCAs after the parts that they move, and each closed fold of
/// parts as its first row.
fn parts_drawn(inputs: &Inputs) -> (Vec<Id>, Vec<InPlace>, Vec<FoldRow>) {
    let project = inputs.project;
    let top = inputs.scope_group();
    let mut out = Vec::new();
    let mut vcas = Vec::new();
    let mut places = Vec::new();
    for id in parts_of(inputs.levels, project) {
        if inputs.hidden(id, top) {
            continue;
        }
        let Some(part) = project.part(id) else { continue };
        let list = if part.role() == Some(Role::Vca) { &mut vcas } else { &mut out };
        list.push(id);
        let Some(&nest) = inputs.open.in_place.get(&id) else { continue };
        if !inputs.shows_in_place(part, nest) {
            continue;
        }
        for inner in project.place_parts(Some(NestId(nest))) {
            let inner = inner.id();
            list.push(inner);
            if !places.iter().any(|place: &InPlace| place.part == inner) {
                places.extend(places_of(part, nest, inner));
            }
        }
    }
    out.append(&mut vcas);
    let (parts, fold_rows) = collapse(inputs, out);
    (parts, places, fold_rows)
}

/// The parts drawn without the parts that a closed fold of parts hides:
/// the first part of each stands for all of it. Also the row that
/// stands for each closed fold.
fn collapse(inputs: &Inputs, parts: Vec<Id>) -> (Vec<Id>, Vec<FoldRow>) {
    let closed: Vec<(u32, &[Id])> = inputs
        .folds()
        .iter()
        .zip(1..)
        .filter(|(fold, _)| fold.kind == ScopeKind::Parts && fold.closed == Some(true) && !inputs.holds_whole_scope(fold))
        .filter_map(|(fold, place)| Some((place, fold.parts.as_deref()?)))
        .collect();
    if closed.is_empty() {
        return (parts, Vec::new());
    }
    let mut rows = Vec::new();
    let mut seen = vec![false; closed.len()];
    let parts = parts
        .into_iter()
        .filter(|&part| match closed.iter().position(|(_, held)| held.contains(&part)) {
            Some(fold) if seen[fold] => false,
            Some(fold) => {
                seen[fold] = true;
                rows.push(FoldRow { part, fold: closed[fold].0 });
                true
            }
            None => true,
        })
        .collect();
    (parts, rows)
}

/// The rows of `part` under its own row: its clip lanes while its lanes
/// are open and it has two or more, its take lanes while they show, and
/// its curve lanes while its lanes are open.
fn lane_rows(open: &OpenRows, part: &Part, rows: &mut Vec<Row>) {
    let id = part.id();
    let lanes_open = open.lanes.contains(&id);
    if lanes_open && part.clip_lanes().nth(1).is_some() {
        rows.extend(part.clip_lanes().map(|lane| Row::of(id, RowKind::Source { lane: lane.id.get() })));
    }
    if open.takes.contains(&id) {
        let most = part.clips.iter().filter_map(|clip| clip.takes.as_ref()).map(|takes| takes.list.len()).filter(|&count| count > 1).max();
        rows.extend((1..=u32::try_from(most.unwrap_or(0)).unwrap_or(u32::MAX)).map(|n| Row::of(id, RowKind::Take { n })));
    }
    if lanes_open {
        rows.extend(part.curve_lanes().map(|lane| Row::of(id, RowKind::Lane { lane: lane.id })));
    }
}

/// Build the row map of a window from its inputs.
pub(crate) fn build(inputs: &Inputs) -> RowMap {
    let project = inputs.project;
    let (parts, places, fold_rows) = parts_drawn(inputs);
    let time = inputs.time();
    let mut rows = Vec::with_capacity(parts.len());
    for &id in &parts {
        rows.push(Row::of(id, RowKind::Part));
        if let Some(part) = project.part(id) {
            lane_rows(inputs.open, part, &mut rows);
        }
    }
    RowMap {
        rows,
        parts,
        scope_parts: parts_of(inputs.levels, project),
        master: inputs.shows_master.then(|| project.master.id()),
        nest: inputs.nest(),
        time,
        places,
        time_folds: inputs.time_folds(time),
        blocks: inputs.blocks(time),
        whole: inputs.whole(),
        fold_rows,
        scope: inputs.scope_span(),
    }
}

/// A value of the model whose change can change the map, kept to compare
/// by its address: the parts with rows of their content, the clips that
/// the scope entered by, the subprojects of the scope.
#[derive(Clone)]
enum Watched {
    Part(Arc<Part>),
    Clip(Arc<Clip>),
    Nest(Arc<Nest>),
    Tempo(Arc<TempoMap>),
}

/// A borrowed [`Watched`].
#[derive(Clone, Copy)]
enum Seen<'a> {
    Part(&'a Arc<Part>),
    Clip(&'a Arc<Clip>),
    Nest(&'a Arc<Nest>),
    Tempo(&'a Arc<TempoMap>),
}

impl Seen<'_> {
    fn same(self, kept: &Watched) -> bool {
        match (self, kept) {
            (Seen::Part(now), Watched::Part(was)) => Arc::ptr_eq(now, was),
            (Seen::Clip(now), Watched::Clip(was)) => Arc::ptr_eq(now, was),
            (Seen::Nest(now), Watched::Nest(was)) => Arc::ptr_eq(now, was),
            (Seen::Tempo(now), Watched::Tempo(was)) => Arc::ptr_eq(now, was),
            _ => false,
        }
    }

    fn kept(self) -> Watched {
        match self {
            Seen::Part(part) => Watched::Part(Arc::clone(part)),
            Seen::Clip(clip) => Watched::Clip(Arc::clone(clip)),
            Seen::Nest(nest) => Watched::Nest(Arc::clone(nest)),
            Seen::Tempo(map) => Watched::Tempo(Arc::clone(map)),
        }
    }
}

/// The values of the model whose content gives rows or time to the map:
/// the return rows open in place, the parts with open lanes or take lanes,
/// the subprojects shown in place (their master is not a row), for each
/// subproject level of the scope its clip and its subproject, and the
/// tempo map while the window has folds (the bars of a time fold).
fn watched<'a>(inputs: &Inputs<'a>) -> impl Iterator<Item = Seen<'a>> {
    let project = inputs.project;
    let open = inputs.open;
    let parts = open.in_place.keys().chain(&open.lanes).chain(&open.takes).filter_map(move |&id| project.part(id)).map(Seen::Part);
    let shown = open.in_place.values().filter_map(move |&nest| project.nest(NestId(nest))).map(Seen::Nest);
    let levels = inputs.levels.iter().filter(|level| level.kind == ScopeKind::Nest).flat_map(move |level| {
        let clip = level.clip.and_then(|clip| project.clip(clip)).map(Seen::Clip);
        let nest = level.id.and_then(|nest| project.nest(NestId(nest))).map(Seen::Nest);
        clip.into_iter().chain(nest)
    });
    let tempo = inputs.folds.map(|_| Seen::Tempo(project.tempo_map()));
    parts.chain(shown).chain(levels).chain(tempo)
}

/// A hash of the parts of the project as the rows read them: their order,
/// their groups, their subprojects and their roles, the master, and the
/// regions of the song (the folds of time).
fn structure(project: &Project) -> u64 {
    let mut hash = FxHasher::default();
    project.master.id().hash(&mut hash);
    folds::hash_regions(project, &mut hash);
    for part in &project.parts {
        (part.id(), part.parent, part.nest.map(|nest| nest.0), part.role().map(|role| std::mem::discriminant(&role))).hash(&mut hash);
    }
    hash.finish()
}

/// What a kept map was built from.
struct Stamp {
    revision: u64,
    structure: u64,
    shows_master: bool,
    watched: Vec<Watched>,
}

impl Stamp {
    fn of(revision: u64, inputs: &Inputs) -> Self {
        Self { revision, structure: structure(inputs.project), shows_master: inputs.shows_master, watched: watched(inputs).map(Seen::kept).collect() }
    }

    /// Whether the inputs are the ones the map was built from. It makes no
    /// allocation.
    fn holds(&self, revision: u64, inputs: &Inputs) -> bool {
        if self.revision != revision || self.shows_master != inputs.shows_master || self.structure != structure(inputs.project) {
            return false;
        }
        let mut now = watched(inputs);
        let same = self.watched.iter().all(|kept| now.next().is_some_and(|seen| seen.same(kept)));
        same && now.next().is_none()
    }
}

/// A kept map, its stamp and its serial.
struct Kept {
    stamp: Stamp,
    serial: u64,
    map: Rc<RowMap>,
}

/// How many maps are kept at most. A window that is not open anymore has
/// no map after its forget; this bound is for ids that nothing forgets.
const KEPT_MAX: usize = 256;

/// The row maps of the windows of each seat.
#[derive(Default)]
pub(crate) struct RowMaps {
    kept: HashMap<(SeatId, WindowId), Kept>,
    serial: u64,
    /// The windows of each seat whose layout gives the master no row.
    masterless: HashSet<(SeatId, WindowId)>,
    /// The pitch maps of the windows of the piano roll.
    pub pitch: pitch::PitchMaps,
}

/// A row map, its serial (another serial means another map), and whether
/// the read built it.
pub(crate) struct Read {
    pub map: Rc<RowMap>,
    pub serial: u64,
    pub built: bool,
}

impl RowMaps {
    /// Whether the layout of the window `window` of the seat `seat` gives
    /// the master a row: true until the layout tells otherwise.
    pub(crate) fn shows_master(&self, seat: SeatId, window: WindowId) -> bool {
        !self.masterless.contains(&(seat, window))
    }

    /// Keep whether the layout of the window `window` of the seat `seat`
    /// gives the master a row.
    pub(crate) fn set_shows_master(&mut self, seat: SeatId, window: WindowId, shown: bool) {
        if shown {
            self.masterless.remove(&(seat, window));
        } else {
            self.masterless.insert((seat, window));
        }
    }

    /// The map of the window `window` of the seat `seat`, whose view state
    /// is at `revision` (`ViewStates::rows_revision`): the kept map while
    /// its inputs stay the same, else a map built now.
    pub(crate) fn read(&mut self, seat: SeatId, window: WindowId, revision: u64, inputs: &Inputs) -> Read {
        if let Some(kept) = self.kept.get(&(seat, window))
            && kept.stamp.holds(revision, inputs)
        {
            return Read { map: Rc::clone(&kept.map), serial: kept.serial, built: false };
        }
        self.serial += 1;
        let map = Rc::new(build(inputs));
        let kept = Kept { stamp: Stamp::of(revision, inputs), serial: self.serial, map: Rc::clone(&map) };
        if self.kept.len() >= KEPT_MAX && !self.kept.contains_key(&(seat, window)) {
            let oldest = self.kept.iter().min_by_key(|(_, kept)| kept.serial).map(|(&key, _)| key);
            oldest.into_iter().for_each(|key| drop(self.kept.remove(&key)));
        }
        self.kept.insert((seat, window), kept);
        Read { map, serial: self.serial, built: true }
    }

    /// Forget the maps of the window `window`, which closed, in each seat.
    pub(crate) fn forget(&mut self, window: WindowId) {
        self.kept.retain(|&(_, of), _| of != window);
        self.masterless.retain(|&(_, of)| of != window);
        self.pitch.forget(window);
    }

    /// Forget the maps of a seat that closed.
    pub(crate) fn close(&mut self, seat: SeatId) {
        self.kept.retain(|&(of, _), _| of != seat);
        self.masterless.retain(|&(of, _)| of != seat);
        self.pitch.close(seat);
    }
}
