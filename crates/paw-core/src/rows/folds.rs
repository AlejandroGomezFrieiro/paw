//! The folds of time and the block folds of a window, as the row map
//! holds them: the closed time folds that its axis draws as narrow
//! columns, the closed block folds, and the folds that hold the whole
//! scope of the window and are open there. A motion takes a closed time
//! fold and a closed block as one step, and a closed block as one row.

use std::hash::{Hash, Hasher};

use schemars::JsonSchema;
use serde::Serialize;

use crate::model::{Id, NestId, Project, Region};
use crate::tempo_api::NestTime;
use crate::view_state::{Fold, ScopeKind, ScopeLevel, parts_of};

use super::{Inputs, WindowTime};

/// How far a beat can be off the edge of a fold and still be on it.
const EPS: f64 = 1e-9;

/// The fewest and the most columns that a closed time fold takes.
const FEWEST_CELLS: i32 = 3;
const MOST_CELLS: i32 = 24;

/// A closed fold of time of a window: the beats `from` to `to`, drawn in
/// `cells` columns with `label` (`Bridge ▸ 8`). `fold` is its place
/// among the folds of the window, from 1; none for a region that the
/// fold level closes, which has no entry. `region` is its region.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct TimeFold {
    pub from: f64,
    pub to: f64,
    pub cells: u32,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fold: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<Id>,
}

/// A closed block fold of a window: the parts `parts` from beat `from` to
/// beat `to` in one frame. `fold` is its place among the folds of the
/// window, from 1. `name` is its name (`Fold` when it has none), and
/// `bars` the bars of its time.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct BlockFold {
    pub fold: u32,
    pub parts: Vec<Id>,
    pub from: f64,
    pub to: f64,
    pub name: String,
    pub bars: i64,
}

impl BlockFold {
    /// Whether the block is on the part `part` at the beat `beat`.
    fn holds(&self, part: Id, beat: f64) -> bool {
        self.parts.contains(&part) && beat >= self.from - EPS && beat < self.to - EPS
    }
}

/// Whether a fold is a block: a range with a list of parts.
fn is_block(fold: &Fold) -> bool {
    fold.kind == ScopeKind::Range && fold.parts.is_some()
}

/// The place of the fold at index `index` of a list, from 1.
fn place(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// Where a move from beat `old` to `new` stops in a stretch that is one
/// step (`from` up to `to`): its start, or its end when the move goes on
/// from its start. None for a beat outside the stretch.
fn one_step(old: f64, new: f64, from: f64, to: f64) -> Option<f64> {
    (new > from + EPS && new < to - EPS).then_some(if new > old && old >= from - EPS { to } else { from })
}

/// Where the cursor on the part `part` goes when it moves from beat `old`
/// to beat `new`: a beat inside a closed time fold is its start, or its
/// end when the cursor moves on from its start. A closed block on the
/// part is one step in the same way (`paw.cursor.over`).
pub(crate) fn over(time_folds: &[TimeFold], blocks: &[BlockFold], part: Option<Id>, old: f64, new: f64) -> f64 {
    let spans = time_folds.iter().map(|span| (span.from, span.to));
    let held = blocks.iter().filter(|block| part.is_some_and(|part| block.parts.contains(&part))).map(|block| (block.from, block.to));
    spans.chain(held).find_map(|(from, to)| one_step(old, new, from, to)).unwrap_or(new)
}

/// The part whose row stands for `part` at the beat `beat` in a move by
/// rows: the first of `parts` that the closed block there holds. None
/// when no closed block holds the part there.
pub(crate) fn stop(blocks: &[BlockFold], parts: &[Id], part: Id, beat: f64) -> Option<Id> {
    let block = blocks.iter().find(|block| block.holds(part, beat))?;
    Some(parts.iter().copied().find(|row| block.parts.contains(row)).unwrap_or(part))
}

/// The time that the scope `levels` shows, in beats of the window, as
/// `paw.scope.span` gives it: the time of each level, cut by the levels
/// around it, up to the subproject that holds it. None when it shows all
/// of the time.
fn scope_span(levels: &[ScopeLevel], project: &Project) -> Option<(f64, f64)> {
    let mut span: Option<(f64, f64)> = None;
    for level in levels.iter().rev() {
        let own = match (level.kind, level.id) {
            (ScopeKind::Nest, Some(id)) => project.nest(NestId(id)).map(|nest| (0.0, nest.length)),
            (ScopeKind::Region, Some(id)) => region(project, id).map(|region| (region.beat, region.beat + region.length)),
            _ => level.from.zip(level.to),
        };
        if let Some((from, to)) = own.filter(|_| level.valid(project)) {
            span = Some(span.map_or((from, to), |(was_from, was_to)| (was_from.max(from), was_to.min(to))));
        }
        if level.kind == ScopeKind::Nest && level.valid(project) {
            break;
        }
    }
    span.map(|(from, to)| (from, from.max(to)))
}

/// The region `id` of the song.
fn region(project: &Project, id: Id) -> Option<&Region> {
    project.markings.regions.iter().find(|region| region.id == id)
}

/// Whether region `a` holds region `b` and is not it. Of two with the
/// same time, the one made first (the smaller id) holds the other.
fn region_holds(a: &Region, b: &Region) -> bool {
    if a.id == b.id {
        return false;
    }
    let (a_end, b_end) = (a.beat + a.length, b.beat + b.length);
    if a.beat > b.beat + EPS || a_end < b_end - EPS {
        return false;
    }
    if (a.beat - b.beat).abs() <= EPS && (a_end - b_end).abs() <= EPS {
        return a.id < b.id;
    }
    true
}

/// The level of each region of `regions` (1 at the top) in the tree of
/// `paw.regions`: the parent of a region is the smallest region that holds
/// it, and of two as small, the later one.
fn depths(regions: &[Region]) -> Vec<u32> {
    let parent = |region: &Region| {
        regions.iter().enumerate().filter(|(_, other)| region_holds(other, region)).min_by(|(_, a), (_, b)| {
            if (a.length - b.length).abs() > EPS {
                return a.length.total_cmp(&b.length);
            }
            b.beat.total_cmp(&a.beat).then(b.id.cmp(&a.id))
        })
    };
    let parents: Vec<Option<usize>> = regions.iter().map(|region| parent(region).map(|(index, _)| index)).collect();
    (0..regions.len())
        .map(|start| {
            let chain = std::iter::successors(Some(start), |&at| parents[at]).take(regions.len() + 1);
            u32::try_from(chain.count()).unwrap_or(u32::MAX)
        })
        .collect()
}

impl Inputs<'_> {
    /// The time that the scope of the window shows.
    fn scope_span(&self) -> Option<(f64, f64)> {
        scope_span(self.levels, self.project)
    }

    /// Whether a fold of parts or a block holds every part of the scope of
    /// the window, and a block all its time too: then the window shows its
    /// inside, and the fold is open there.
    pub(super) fn holds_whole_scope(&self, fold: &Fold) -> bool {
        let Some(parts) = &fold.parts else { return false };
        let whole_parts = !self.levels.is_empty()
            && self.levels.iter().any(ScopeLevel::limits)
            && parts_of(self.levels, self.project).iter().all(|part| parts.contains(part));
        if !whole_parts || !is_block(fold) {
            return whole_parts;
        }
        match (self.scope_span(), fold.from.zip(fold.to)) {
            (Some((from, to)), Some((fold_from, fold_to))) => fold_from <= from + EPS && fold_to >= to - EPS,
            _ => false,
        }
    }

    /// The places (from 1) of the folds of parts and the blocks of the
    /// window that hold its whole scope.
    pub(super) fn whole(&self) -> Vec<u32> {
        self.folds().iter().enumerate().filter(|(_, fold)| self.holds_whole_scope(fold)).map(|(index, _)| place(index)).collect()
    }

    /// The closed block folds that the window draws, in the order they
    /// were made: a block that holds the whole scope is open there.
    pub(super) fn blocks(&self, time: WindowTime) -> Vec<BlockFold> {
        self.folds()
            .iter()
            .enumerate()
            .filter(|(_, fold)| is_block(fold) && fold.closed == Some(true) && !self.holds_whole_scope(fold))
            .filter_map(|(index, fold)| {
                let (from, to) = (fold.from?, fold.to?);
                let name = fold.name.clone().unwrap_or_else(|| "Fold".to_owned());
                Some(BlockFold { fold: place(index), parts: fold.parts.clone()?, from, to, name, bars: self.bars(time, from, to) })
            })
            .collect()
    }

    /// The number of bars from beat `from` to beat `to` of the window, in
    /// the time `time`.
    fn bars(&self, time: WindowTime, from: f64, to: f64) -> i64 {
        let own = time.clip.and_then(|clip| NestTime::of(self.project, clip));
        let (map, origin) = match &own {
            Some(own) => (&own.map, 0.0),
            None => (&**self.project.tempo_map(), time.origin),
        };
        map.bar_of(from.max(to - 1e-6) + origin) - map.bar_of(from + origin) + 1
    }

    /// Whether the region `id` at the level `depth` is closed: as its
    /// entry says, else by the fold level of the window.
    fn region_closed(&self, id: Id, depth: u32) -> Option<Option<usize>> {
        let entry = self.folds().iter().position(|fold| fold.kind == ScopeKind::Region && fold.id == Some(id));
        let closed = match entry {
            Some(index) => self.folds()[index].closed == Some(true),
            None => self.folds.and_then(|folds| folds.level).is_some_and(|level| depth > level),
        };
        closed.then_some(entry)
    }

    /// The closed time folds of the window, in order of time: the
    /// outermost of folds inside each other, and folds that overlap as
    /// one. A fold that holds all the time of the scope is open there.
    pub(super) fn time_folds(&self, time: WindowTime) -> Vec<TimeFold> {
        let Some(window) = self.folds else { return Vec::new() };
        let mut list = Vec::new();
        let mut add = |from: f64, to: f64, name: &str, fold: Option<usize>, region: Option<Id>| {
            if to > from {
                let label = format!("{name} ▸ {}", self.bars(time, from, to));
                list.push(TimeFold { from, to, cells: 0, label, fold: fold.map(place), region });
            }
        };
        let mut regions: Vec<Region> = self.project.markings.regions.clone();
        regions.sort_by(|a, b| a.beat.total_cmp(&b.beat).then(b.length.total_cmp(&a.length)).then(a.id.cmp(&b.id)));
        for (region, depth) in regions.iter().zip(depths(&regions)) {
            if let Some(entry) = self.region_closed(region.id, depth) {
                let named = entry.and_then(|index| window.folds[index].name.as_deref());
                add(region.beat, region.beat + region.length, named.unwrap_or(region.name.as_deref().unwrap_or("")), entry, Some(region.id));
            }
        }
        for (index, fold) in window.folds.iter().enumerate() {
            if fold.kind == ScopeKind::Range && !is_block(fold) && fold.closed == Some(true)
                && let (Some(from), Some(to)) = (fold.from, fold.to)
            {
                add(from, to, fold.name.as_deref().unwrap_or("Fold"), Some(index), None);
            }
        }
        merged(list, self.scope_span())
    }
}

/// The time folds `list` in order of time, without those that hold all of
/// the scope `scope`, and with those that overlap as one, each with the
/// columns of its label. A merged fold keeps the label, the place and the
/// region of its first fold, and its bars count only that first fold:
/// folds of 0 to 8 (`Intro`) and 4 to 12 give `Intro ▸ 2` for the beats 0
/// to 12, as `paw.folds` did before the kernel made the folds.
fn merged(mut list: Vec<TimeFold>, scope: Option<(f64, f64)>) -> Vec<TimeFold> {
    list.sort_by(|a, b| a.from.total_cmp(&b.from).then(b.to.total_cmp(&a.to)));
    let mut out: Vec<TimeFold> = Vec::with_capacity(list.len());
    for span in list {
        let whole = scope.is_some_and(|(from, to)| span.from <= from + EPS && span.to >= to - EPS);
        match out.last_mut() {
            _ if whole => {}
            Some(last) if span.from < last.to - EPS => last.to = last.to.max(span.to),
            _ => out.push(span),
        }
    }
    for span in &mut out {
        let width = paw_scene::cells::text_width(&span.label).saturating_add(2);
        span.cells = u32::try_from(width.clamp(FEWEST_CELLS, MOST_CELLS)).unwrap_or(3);
    }
    out
}

/// Hash what the folds of time read of the regions of the song.
pub(super) fn hash_regions(project: &Project, hash: &mut impl Hasher) {
    for region in &project.markings.regions {
        (region.id, region.beat.to_bits(), region.length.to_bits(), &region.name).hash(hash);
    }
}
