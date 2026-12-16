//! Where the song places each subproject (nest): every instance of each
//! nest, at any depth, as song beats, and the nests that only frozen blocks
//! place. The sync plays the parts of a nest at these places
//! (`sync/nests.rs`), and the project graph composes them
//! (`model/project_graph.rs`).

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use rustc_hash::FxHasher;

use super::Timing;
use crate::model::{Clip, ClipContent, Id, NestId, NestPlay, Part, Project};

/// Where a nest plays in the song: one nest clip (or a chain of them, for a
/// nest inside a nest), as song beats.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Instance {
    /// Tells the instance apart: the clip, and the instances it is in.
    pub key: u64,
    /// The song's beat where the window starts and ends.
    pub from: f64,
    pub to: f64,
    /// Where the nest's beats are in the song.
    pub timing: Timing,
    /// The one part of the nest that this instance plays (a stem), or
    /// None for all of them.
    pub only: Option<Id>,
    /// The part that holds the nest clip (the song's or a nest's).
    pub row: Id,
}

impl Instance {
    /// The song's beat of a beat of the nest.
    pub(crate) fn song_beat(&self, beat: f64) -> f64 {
        self.timing.song_beat(beat)
    }

    /// The song's beat of the nest's beat 0.
    pub(crate) fn zero(&self) -> f64 {
        self.timing.zero()
    }

    /// Whether this instance plays part `part` of its nest.
    pub(crate) fn plays(&self, part: Id) -> bool {
        self.only.is_none_or(|only| only == part)
    }
}

/// The instances of every nest the song plays, by nest, in the order of
/// their places; the part each nest's master plays into: the part of its
/// first clip that plays its mix; the row each stem plays into: the part
/// of the first clip that plays that one part; and the nests that frozen
/// blocks would have played, with the nests inside them.
#[derive(Default)]
pub(crate) struct Placed {
    pub instances: HashMap<NestId, Vec<Instance>>,
    pub hosts: HashMap<NestId, Id>,
    pub stems: HashMap<Id, Id>,
    frozen: HashSet<NestId>,
}

impl Placed {
    pub(crate) fn of(project: &Project) -> Self {
        let mut placed = Self::default();
        if project.nests.is_empty() {
            return placed;
        }
        let replaced: HashSet<Id> = project.all_parts().flat_map(|t| crate::model::freeze::replaced_blocks(t)).collect();
        // The clips of each place: the song's (None) or a nest's.
        let mut clips: HashMap<Option<NestId>, Vec<(&Part, &Arc<Clip>)>> = HashMap::new();
        for t in project.all_parts() {
            for c in t.clips.iter() {
                if let ClipContent::Nest { nest, play, .. } = &c.content {
                    clips.entry(t.nest).or_default().push((t, c));
                    match play {
                        NestPlay::Master => {
                            placed.hosts.entry(*nest).or_insert(t.id());
                        }
                        NestPlay::Part(stem) => {
                            placed.stems.entry(*stem).or_insert(t.id());
                        }
                    }
                }
            }
        }
        // From the song down, at most as deep as the model allows.
        let song = Instance {
            key: 0,
            from: f64::NEG_INFINITY,
            to: f64::INFINITY,
            timing: Timing::Shift(0.0),
            only: None,
            row: project.master.id(),
        };
        let mut stack: Vec<(Option<NestId>, Instance, usize)> = vec![(None, song, 0)];
        // The nests that a frozen block places, with the one part of each
        // that it plays (None: all), and their depth.
        let mut resting: Vec<(NestId, Option<Id>, usize)> = Vec::new();
        while let Some((place, outer, depth)) = stack.pop() {
            if depth > crate::model::MAX_DEPTH {
                continue;
            }
            for (t, c) in clips.get(&place).into_iter().flatten() {
                let ClipContent::Nest { nest, offset, play } = &c.content else {
                    continue;
                };
                // A stem of the outer nest plays the nests of that part only.
                if c.muted || !outer.plays(t.id()) {
                    continue;
                }
                let only = stem_of(*play);
                // The clip of the freeze of a block plays its file: the
                // block places nothing of its nest.
                if replaced.contains(&c.id) {
                    resting.push((*nest, only, depth + 1));
                    continue;
                }
                let Some(held) = project.nest(*nest) else {
                    continue;
                };
                let timing = held.timing(project.tempo_map(), place.map(|_| &outer.timing), c.start, *offset);
                let start = outer.song_beat(c.start);
                let from = start.max(outer.from);
                let to = outer.song_beat(c.start + c.length).min(outer.to);
                if to <= from {
                    continue;
                }
                let mut hash = FxHasher::default();
                (outer.key, c.id).hash(&mut hash);
                let inner = Instance { key: hash.finish(), from, to, timing, only, row: t.id() };
                placed.instances.entry(*nest).or_default().push(inner.clone());
                stack.push((Some(*nest), inner, depth + 1));
            }
        }
        // A frozen block holds the sound of every nest that its nest places,
        // at any depth: these rest too where no live block places them.
        let mut seen: HashSet<(NestId, Option<Id>)> = HashSet::new();
        while let Some((nest, only, depth)) = resting.pop() {
            if depth > crate::model::MAX_DEPTH || !seen.insert((nest, only)) {
                continue;
            }
            placed.frozen.insert(nest);
            for (t, c) in clips.get(&Some(nest)).into_iter().flatten() {
                let ClipContent::Nest { nest: inner, play, .. } = &c.content else {
                    continue;
                };
                if c.muted || only.is_some_and(|o| o != t.id()) {
                    continue;
                }
                resting.push((*inner, stem_of(*play), depth + 1));
            }
        }
        for list in placed.instances.values_mut() {
            list.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.key.cmp(&b.key)));
        }
        placed
    }

    /// The nests that frozen blocks place, at any depth, and no live block
    /// does: their devices rest.
    pub(crate) fn resting(&self) -> impl Iterator<Item = NestId> + '_ {
        self.frozen.iter().copied().filter(|n| !self.instances.contains_key(n))
    }
}

/// The one part of its nest that a block plays (a stem), or None for all.
fn stem_of(play: NestPlay) -> Option<Id> {
    match play {
        NestPlay::Part(stem) => Some(stem),
        NestPlay::Master => None,
    }
}

/// Whether a nest part has no sound of its own, so that a clip that plays
/// it alone places its clips on the row of that clip (the pass mode).
pub(crate) fn passes(t: &Part) -> bool {
    t.devices().is_empty() && t.volume() == 0.0 && t.pan() == 0.0 && t.curve_lanes().next().is_none() && !t.is_muted()
}
