//! The pitch map of each window of the piano roll (ADR 0153): the rows of
//! pitch that the window shows with its folds, the pitches with a note,
//! and the clips that it edits with their places. The motions of the
//! roll and Lua (`paw.roll_window`) read it.
//!
//! A read compares the stamp of the inputs of a map and builds the map
//! again only when it changed: a move, a scroll and a zoom do not change
//! it.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;

use crate::closing::Closing;
use crate::model::modifiers::{Modifier, Stack};
use crate::model::{Clip, ClipContent, Id, Part, Project};
use crate::view_state::{FoldMode, Look, PitchFolds, RollWindow, ScopeLevel, SeatId, WindowId, parts_of};

/// The highest pitch.
const TOP: u8 = 127;
/// The smallest run of hidden pitches that shows as a gap row.
const GAP: u8 = 3;
/// The pitch whose row shows when the folds hide every row.
const ALWAYS: u8 = 60;

/// A row of the roll: the pitch `pitch` (`count` 1), or a gap row of
/// `count` hidden pitches from `pitch` down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
pub(crate) struct PitchRow {
    pub pitch: u8,
    pub count: u8,
}

/// A clip that the window edits, on the part `part`: its start in the
/// song, its offset in beats from the start of the active clip, its
/// length, and the semitones that the top of its stack moves its notes
/// (a `transpose`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct EditedClip {
    pub id: Id,
    pub part: Id,
    pub start: f64,
    pub offset: f64,
    pub length: f64,
    pub shift: i64,
}

/// What a window of the roll shows in its rows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct PitchMap {
    /// The rows from pitch 127 down. Always one row at least.
    pub rows: Vec<PitchRow>,
    /// The gap rows between two rows that show.
    pub gaps: u32,
    /// The pitches with a note in the clips edited, and with a note of
    /// what they play when the look shows it, from the highest down.
    pub used: Vec<u8>,
    /// The clips edited, the active clip first. Empty with no clip open.
    pub clips: Vec<EditedClip>,
    /// The row of each pitch: its own row or the gap row that holds it.
    #[serde(skip)]
    #[schemars(skip)]
    index: Vec<Option<u16>>,
}

impl PitchMap {
    /// The place in `rows` of the row that shows `pitch`: its own row, the
    /// gap row that holds it, else the row of the nearest pitch that shows.
    pub(crate) fn near(&self, pitch: i64) -> usize {
        for d in 0..=i64::from(TOP) {
            for at in [pitch - d, pitch + d] {
                if let Some(row) = usize::try_from(at).ok().and_then(|at| self.index.get(at).copied().flatten()) {
                    return usize::from(row);
                }
            }
        }
        0
    }

    /// True when the folds hide a row.
    pub(crate) fn folded(&self) -> bool {
        self.rows.len() <= usize::from(TOP)
    }

    /// The pitch `n` rows under `pitch` (over it when `n` is below 0): a
    /// gap row is one row. It stops at the first and the last row.
    pub(crate) fn moved(&self, pitch: i64, n: i64) -> i64 {
        let last = i64::try_from(self.rows.len()).unwrap_or(1) - 1;
        let at = i64::try_from(self.near(pitch)).unwrap_or(0).saturating_add(n).clamp(0, last);
        usize::try_from(at).ok().and_then(|at| self.rows.get(at)).map_or(pitch, |row| i64::from(row.pitch))
    }

    /// The clip edited that a new note at `beat` (from the start of the
    /// active clip) goes into: the active one, unless the beat is outside
    /// it and inside another (`paw.roll_clips.target`).
    pub(crate) fn target(&self, beat: f64) -> Option<&EditedClip> {
        const EPS: f64 = 1e-9;
        let active = self.clips.first()?;
        let inside = |clip: &&EditedClip| beat >= clip.offset - EPS && beat < clip.offset + clip.length - EPS;
        if inside(&active) {
            return Some(active);
        }
        self.clips.iter().find(inside).or(Some(active))
    }

    /// The beats that the cursor can reach, from the start of the active
    /// clip: the stretch of the clips edited. None with no clip open.
    pub(crate) fn span(&self) -> Option<(f64, f64)> {
        let first = self.clips.first()?;
        let start = (first.offset, first.offset + first.length);
        Some(self.clips.iter().fold(start, |(lo, hi), clip| (lo.min(clip.offset), hi.max(clip.offset + clip.length))))
    }
}

/// The rows of a window with `folds` (none: all open), the pitches with a
/// note in `used` (`paw.roll_rows.rows`).
fn rows_of(folds: Option<&PitchFolds>, used: &[bool; 128]) -> (Vec<PitchRow>, u32) {
    let mut hidden = [false; 128];
    for &pitch in folds.map_or(&[][..], |folds| &folds.hidden) {
        if let Some(slot) = hidden.get_mut(usize::from(pitch)) {
            *slot = true;
        }
    }
    let bare = folds.is_some_and(|folds| folds.mode == FoldMode::Bare);
    let shows = |pitch: usize| !hidden[pitch] || used[pitch];
    let mut rows = Vec::new();
    let mut gaps = 0;
    let mut pitch = usize::from(TOP) + 1;
    while pitch > 0 {
        let top = pitch - 1;
        if shows(top) {
            rows.push(PitchRow { pitch: byte(top), count: 1 });
            pitch -= 1;
            continue;
        }
        while pitch > 0 && !shows(pitch - 1) {
            pitch -= 1;
        }
        let count = top + 1 - pitch;
        if !bare && count >= usize::from(GAP) {
            rows.push(PitchRow { pitch: byte(top), count: byte(count) });
            if top < usize::from(TOP) && pitch > 0 {
                gaps += 1;
            }
        }
    }
    if rows.is_empty() {
        rows.push(PitchRow { pitch: ALWAYS, count: 1 });
    }
    (rows, gaps)
}

fn byte(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

/// The row of each pitch.
fn index_of(rows: &[PitchRow]) -> Vec<Option<u16>> {
    let mut index = vec![None; 128];
    for (at, row) in rows.iter().enumerate() {
        let low = row.pitch + 1 - row.count;
        for pitch in low..=row.pitch {
            index[usize::from(pitch)] = u16::try_from(at).ok();
        }
    }
    index
}

/// The top of a stack that the ink holds (`paw.modifiers.prefix`): the
/// semitones of its `transpose` entries and how many entries it is. An
/// entry is in the top while each entry before it that is on is a
/// `transpose` or a `velocity` that only adds, for all of the clip.
struct Prefix {
    transpose: i64,
    entries: usize,
}

fn in_top(entry: &Modifier) -> bool {
    if entry.scope.is_some() {
        return false;
    }
    match entry.kind.as_str() {
        "transpose" => true,
        "velocity" => entry.params.as_object().is_none_or(|params| params.keys().all(|name| name == "add")),
        _ => false,
    }
}

fn prefix(stack: &Stack) -> Prefix {
    let mut out = Prefix { transpose: 0, entries: 0 };
    for (at, entry) in stack.0.iter().enumerate() {
        if entry.is_on() {
            if !in_top(entry) {
                break;
            }
            if entry.kind.as_str() == "transpose" {
                out.transpose += semitones(entry);
            }
        }
        out.entries = at + 1;
    }
    out
}

/// The semitones of a `transpose` entry: the whole semitone at or under
/// its value, from -127 to 127.
fn semitones(entry: &Modifier) -> i64 {
    let value = entry.params.get("semitones").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let floor = (-127_i8..=127).rev().find(|&n| f64::from(n) <= value);
    floor.map_or(if value < 0.0 { -127 } else { 0 }, i64::from)
}

/// True when the clip plays something other than its ink: an entry of its
/// stack past the top, or an entry of the stack of its lane.
fn past_ink(clip: &Clip, lane: &Stack) -> bool {
    clip.stack.0.iter().any(|entry| entry.is_on() && !in_top(entry)) || lane.changes()
}

/// The pitches that the MIDI clip `id` plays through its stacks, after the
/// first `ink` entries of its stack (`paw.api.clip_played`).
pub(crate) type Played<'a> = &'a dyn Fn(Id, usize) -> Vec<u8>;

/// What a pitch map is made from.
pub(crate) struct PitchInputs<'a> {
    pub project: &'a Project,
    pub roll: &'a RollWindow,
    /// The scope of the window: a clip edited of a part that it does not
    /// show is left out, but the active clip.
    pub levels: &'a [ScopeLevel],
    pub played: Played<'a>,
}

/// A clip that the window edits, with its part.
struct Editable<'a> {
    clip: &'a Arc<Clip>,
    part: &'a Arc<Part>,
}

impl PitchInputs<'_> {
    /// The MIDI clip `id` with its part, if it is there.
    fn midi(&self, id: Id) -> Option<Editable<'_>> {
        let clip = self.project.clip(id)?;
        matches!(clip.playable(), Some(ClipContent::Midi { .. })).then_some(())?;
        let (part, _) = self.project.find_clip(id)?;
        Some(Editable { clip, part: self.project.part(part)? })
    }

    /// The clips that the window edits, the active clip first.
    fn editable(&self) -> Vec<Editable<'_>> {
        let Some(active) = self.roll.clip.and_then(|id| self.midi(id)) else { return Vec::new() };
        let shown = self.levels.iter().any(ScopeLevel::limits).then(|| parts_of(self.levels, self.project));
        let in_scope = |clip: &Editable<'_>| shown.as_ref().is_none_or(|parts| parts.contains(&clip.part.id()));
        let others = self.roll.edited.iter().filter(|&&id| Some(id) != self.roll.clip).filter_map(|&id| self.midi(id));
        std::iter::once(active).chain(others.filter(in_scope)).collect()
    }

    /// Whether the window shows what its clips play: its look, else the
    /// look that its active clip asks for.
    fn shows_played(&self, active: &Editable<'_>) -> bool {
        let look = self.roll.look.unwrap_or_else(|| {
            if past_ink(active.clip, active.part.lane_stack(active.clip)) { Look::NotesPlayed } else { Look::Notes }
        });
        look != Look::Notes
    }
}

/// The pitch map of a window from its inputs.
pub(crate) fn build(inputs: &PitchInputs<'_>) -> PitchMap {
    let editable = inputs.editable();
    let mut used = [false; 128];
    let played = editable.first().is_some_and(|active| inputs.shows_played(active));
    let start = editable.first().map_or(0.0, |active| active.clip.start);
    let mut clips = Vec::with_capacity(editable.len());
    for Editable { clip, part } in &editable {
        let top = prefix(&clip.stack);
        if let Some(ClipContent::Midi { notes, .. }) = clip.playable() {
            for note in notes.iter() {
                let pitch = (i64::from(note.pitch) + top.transpose).clamp(0, i64::from(TOP));
                used[usize::try_from(pitch).unwrap_or(0)] = true;
            }
        }
        if played && (clip.stack.changes() || part.lane_stack(clip).changes()) {
            for pitch in (inputs.played)(clip.id, top.entries) {
                if let Some(slot) = used.get_mut(usize::from(pitch)) {
                    *slot = true;
                }
            }
        }
        clips.push(EditedClip { id: clip.id, part: part.id(), start: clip.start, offset: clip.start - start, length: clip.length, shift: top.transpose });
    }
    let (rows, gaps) = rows_of(inputs.roll.folds.as_ref(), &used);
    let index = index_of(&rows);
    let used = (0..=TOP).rev().filter(|&pitch| used[usize::from(pitch)]).collect();
    PitchMap { rows, gaps, used, clips, index }
}

/// What a map was built from: the view state of its window, and each clip
/// edited with its part (the stack of its lane). The stamp holds the
/// `Arc` of each, so that a new clip or part cannot take its address.
struct Stamp {
    roll: RollWindow,
    levels: Vec<ScopeLevel>,
    watched: Vec<Watched>,
}

/// A clip edited and its part as the project held them, or none when the
/// project did not hold them.
type Watched = (Option<Arc<Clip>>, Option<Arc<Part>>);

fn same<T>(now: Option<&Arc<T>>, was: Option<&Arc<T>>) -> bool {
    match (now, was) {
        (Some(now), Some(was)) => Arc::ptr_eq(now, was),
        (None, None) => true,
        _ => false,
    }
}

impl Stamp {
    fn of(inputs: &PitchInputs<'_>) -> Self {
        let watched = watched(inputs).map(|(clip, part)| (clip.cloned(), part.cloned())).collect();
        Self { roll: inputs.roll.clone(), levels: inputs.levels.to_vec(), watched }
    }

    /// Whether the inputs are the ones the map was built from. A move of
    /// the cursor or a scroll keeps the map.
    fn holds(&self, inputs: &PitchInputs<'_>) -> bool {
        let roll = inputs.roll;
        let same_view = self.roll.clip == roll.clip && self.roll.edited == roll.edited && self.roll.folds == roll.folds && self.roll.look == roll.look;
        same_view && self.levels == inputs.levels && self.watches(watched(inputs))
    }

    /// Whether `now` gives the clips and parts of the stamp, in its order.
    fn watches<'a>(&self, mut now: impl Iterator<Item = (Option<&'a Arc<Clip>>, Option<&'a Arc<Part>>)>) -> bool {
        let kept = self.watched.iter().all(|(clip, part)| {
            now.next().is_some_and(|(now_clip, now_part)| same(now_clip, clip.as_ref()) && same(now_part, part.as_ref()))
        });
        kept && now.next().is_none()
    }
}

fn watched<'a>(inputs: &'a PitchInputs<'a>) -> impl Iterator<Item = (Option<&'a Arc<Clip>>, Option<&'a Arc<Part>>)> + 'a {
    let project = inputs.project;
    let ids = inputs.roll.clip.into_iter().chain(inputs.roll.edited.iter().copied());
    ids.map(move |id| (project.clip(id), project.find_clip(id).and_then(|(part, _)| project.part(part))))
}

struct Kept {
    stamp: Stamp,
    serial: u64,
    map: Rc<PitchMap>,
}

/// The pitch maps of the windows of the roll of each seat.
#[derive(Default)]
pub(crate) struct PitchMaps {
    kept: HashMap<(SeatId, WindowId), Kept>,
    serial: u64,
}

/// A pitch map, its serial (another serial means another map), and
/// whether the read built it.
pub(crate) struct PitchRead {
    pub map: Rc<PitchMap>,
    pub serial: u64,
    pub built: bool,
}

impl PitchMaps {
    /// The map of the window `window` of the seat `seat`: the kept map
    /// while its inputs stay the same, else a map built now.
    pub(crate) fn read(&mut self, seat: SeatId, window: WindowId, inputs: &PitchInputs<'_>) -> PitchRead {
        if let Some(kept) = self.kept.get(&(seat, window))
            && kept.stamp.holds(inputs)
        {
            return PitchRead { map: Rc::clone(&kept.map), serial: kept.serial, built: false };
        }
        self.serial += 1;
        let map = Rc::new(build(inputs));
        self.kept.insert((seat, window), Kept { stamp: Stamp::of(inputs), serial: self.serial, map: Rc::clone(&map) });
        PitchRead { map, serial: self.serial, built: true }
    }

}

impl Closing for PitchMaps {
    fn forget_window(&mut self, seat: SeatId, window: WindowId) {
        self.kept.remove(&(seat, window));
    }

    fn close_seat(&mut self, seat: SeatId) {
        self.kept.retain(|&(of, _), _| of != seat);
    }
}

#[cfg(test)]
mod tests;
