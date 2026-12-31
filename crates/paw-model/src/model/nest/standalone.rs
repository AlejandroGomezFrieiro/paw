//! A nest, or a view of parts over a time, as a project of its own
//! (`:export project <folder>/` in its window; `nest.md` 3.6, 4.3).
//!
//! The project that this module makes is a copy: the song does not change.
//! Its tempo and meter are the map of the place where the nest or the view
//! plays, from its start: a nest that follows the song's tempo or meter
//! gets the song's map from its first block, so that it plays as it plays
//! there. The nests inside go along as nests. The session writes the
//! project to a folder (`session/export.rs`).

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use paw_types::{SigPoint, TempoMap, TempoPoint, tempo::EPS};
use serde_json::{Map, Value};

use super::time::song_tempos_from;
use super::{Nest, NestId, NestMeter, NestTempo, placed_clip, placed_lane};
use crate::model::graph::Routes;
use crate::model::{ClipContent, Id, Project, Part, Send};

/// A project made of a part of another, and what changed on the way.
#[derive(Debug)]
pub struct Standalone {
    pub project: Project,
    /// The routes that pointed out of the part and were cut, in words.
    pub changes: Vec<String>,
}

/// The tempo and meter of `map` from its beat `zero` for `length` beats,
/// as a map that starts at beat 0. A change at or after the end is left out.
fn map_over(map: &TempoMap, zero: f64, length: f64) -> TempoMap {
    let mut tempos = song_tempos_from(map, zero);
    tempos.retain(|p| p.beat < length - EPS);
    TempoMap::new(&tempos, &signatures_over(map, zero, length))
}

/// The meter of `map` from its beat `zero` for `length` beats, from beat 0.
fn signatures_over(map: &TempoMap, zero: f64, length: f64) -> Vec<SigPoint> {
    let (num, den) = map.signature(zero);
    let mut sigs = vec![SigPoint { beat: 0.0, num, den }];
    sigs.extend(
        map.signatures()
            .filter(|s| s.beat > zero + EPS && s.beat < zero + length - EPS)
            .map(|s| SigPoint { beat: s.beat - zero, ..s }),
    );
    sigs
}

/// The key that a subproject's meta gives (`meta.key`, as `paw.harmony`
/// names it), taken out of the meta. None when it has none.
fn key_of(meta: &mut Map<String, Value>) -> Option<String> {
    match meta.remove("key") {
        Some(Value::String(key)) if !key.is_empty() => Some(key),
        _ => None,
    }
}

impl Project {
    /// The map of the place `place`: the song's, or the map of the nest
    /// as it plays where it plays first.
    fn place_map(&self, place: Option<NestId>) -> TempoMap {
        match place.and_then(|id| self.nest(id)) {
            Some(nest) => self.played_map(nest),
            None => (**self.tempo_map()).clone(),
        }
    }

    /// The first block of nest `id`: the place that holds it and the beat
    /// of that place where the nest's beat 0 is. A block of the song comes
    /// before a block inside another nest; then the earliest.
    fn first_block(&self, id: NestId) -> Option<(Option<NestId>, f64)> {
        self.all_parts()
            .flat_map(|t| t.clips.iter().map(move |c| (t.nest, c)))
            .filter_map(|(place, c)| match &c.content {
                ClipContent::Nest { nest, offset, .. } if *nest == id => Some((place, c.start - offset)),
                _ => None,
            })
            .min_by(|a, b| a.0.is_some().cmp(&b.0.is_some()).then(a.1.total_cmp(&b.1)))
    }

    /// The map of a nest as its first block plays it, from its beat 0: its
    /// own tempo and meter, or those of the place there. A nest that no
    /// block places takes the song's from its start, or the tempo it kept.
    /// A held time of a mark of the nest counts in this map.
    pub(crate) fn played_map(&self, nest: &Nest) -> TempoMap {
        let first = self.first_block(nest.id);
        let (place, zero) = first.unwrap_or((None, 0.0));
        // The graph has no cycle (`check_graph`): the place is a nest above.
        let around = self.place_map(place);
        let tempos: Vec<TempoPoint> = match &nest.tempo {
            NestTempo::Own { .. } => nest.own_tempos(),
            NestTempo::Follow { kept } if first.is_none() && !kept.is_empty() => {
                kept.iter().map(|c| TempoPoint { beat: c.beat, bpm: c.bpm, ramp: c.ramp }).collect()
            }
            NestTempo::Follow { .. } => song_tempos_from(&around, zero),
        };
        let sigs: Vec<SigPoint> = match &nest.meter {
            NestMeter::Own { changes } => {
                changes.iter().map(|c| SigPoint { beat: c.beat, num: c.num, den: c.den }).collect()
            }
            NestMeter::Follow => signatures_over(&around, zero, nest.length),
        };
        TempoMap::new(&tempos, &sigs)
    }

    /// The map that the clips of a part of `place` count their seconds in:
    /// the song's, or that of the nest as its first block plays it. A nest
    /// that follows the tempo and that no block plays counts in the song's.
    pub fn clip_map(&self, place: Option<NestId>) -> Arc<TempoMap> {
        match place.and_then(|id| self.nest(id)) {
            Some(nest) if nest.has_own_tempo() || self.first_block(nest.id).is_some() => {
                Arc::new(self.played_map(nest))
            }
            _ => self.tempo_map().clone(),
        }
    }

    /// The nests that the clips of `parts` place, and the nests inside
    /// those, all the way down.
    fn nests_below<'a>(&self, parts: impl IntoIterator<Item = &'a Part>) -> BTreeSet<NestId> {
        let held = self.nests_held();
        let mut stack: Vec<NestId> = parts
            .into_iter()
            .flat_map(|t| t.clips.iter().chain(&t.cues))
            .filter_map(|c| match &c.content {
                ClipContent::Nest { nest, .. } => Some(*nest),
                _ => None,
            })
            .collect();
        let mut out = BTreeSet::new();
        while let Some(id) = stack.pop() {
            if out.insert(id) {
                stack.extend(held.get(&Some(id)).into_iter().flatten().copied());
            }
        }
        out
    }

    /// A project of `parts` (now the song's) with `master`, the nests
    /// that they place, and the tempo and meter of `map`.
    fn made_of(&self, name: &str, master: Part, parts: Vec<Part>, map: TempoMap) -> Project {
        let inner = self.nests_below(&parts);
        let mut out = Project {
            name: name.to_string(),
            master: Arc::new(master),
            meta_times: self.meta_times.clone(),
            ..Project::default()
        };
        out.parts = parts.into_iter().map(Arc::new).collect();
        out.parts.extend(
            self.parts
                .iter()
                .filter(|t| t.nest.is_some_and(|n| inner.contains(&n)))
                .cloned(),
        );
        out.racks = self.racks_linked_by(out.parts.iter().map(|t| &**t).chain([&*out.master]));
        out.linked_notes = self.notes_linked_by(out.parts.iter().map(|t| &**t).chain([&*out.master]));
        out.nests = inner.iter().filter_map(|id| Some((*id, self.nest(*id)?.clone()))).collect();
        out.set_tempo_map(map);
        out
    }

    /// Nest `id` as a project of its own: its parts are the song's, its
    /// master the master, its marks, data and sections the project's, its key
    /// (`meta.key`) the project's key, and its tempo and meter as its
    /// first block plays them. The nests inside it stay nests.
    pub fn nest_standalone(&self, id: NestId) -> Result<Standalone> {
        let nest = self.nest(id).with_context(|| format!("no subproject {id}"))?;
        let from_master = |to: Id| if to == nest.master { self.master.id } else { to };
        let routes = Routes::of(self);
        let parts: Vec<Part> = self
            .nest_parts(id)
            .filter(|t| t.id != nest.master)
            .map(|t| {
                let mut copy = (**t).clone();
                copy.nest = None;
                let mut sends = routes.sends(t);
                sends.iter_mut().for_each(|s| s.target = from_master(s.target));
                copy.hold_routes(self.output_with(&routes, t.id), &sends);
                copy
            })
            .collect();
        let mut master = (**self.part(nest.master).context("its master part is gone")?).clone();
        master.hold_routes(None, &[]);
        master.set_id(self.master.id);
        master.nest = None;
        let map = map_over(&self.played_map(nest), 0.0, nest.length);
        let mut project = self.made_of(&nest.name, master, parts, map);
        project.meta = nest.meta.clone();
        project.sections = nest.sections.clone();
        project.markings = nest.markings.clone();
        project.key = key_of(&mut project.meta).or_else(|| self.key.clone());
        let changes = project.settle_routes();
        project.validate()?;
        Ok(Standalone { project, changes })
    }

    /// The parts `parts` (of one place) from beat `from` to `to` of that
    /// place as a project named `name`: copies of the parts with their
    /// devices, their clips and lanes in the time from beat 0, the marks,
    /// regions and key changes that fit in the time, the data and sections of the
    /// place, the tempo and meter of the time, and a master with no devices. A route to a part that is not in the
    /// view is cut, and each cut is told. A clip that crosses an edge and
    /// cannot be cut there is an error.
    pub fn view_standalone(&self, name: &str, parts: &[Id], from: f64, to: f64) -> Result<Standalone> {
        if !(from.is_finite() && to.is_finite() && to - from > EPS) {
            bail!("the view has no time to write");
        }
        let place = self.view_place(parts)?;
        self.check_cuts(parts, from, to)?;
        let ids: HashSet<Id> = parts.iter().copied().collect();
        // The master of the place is the project's master.
        let master_of_place = place.and_then(|n| self.nest(n)).map_or(self.master.id, |n| n.master);
        let name_of = |id: Id| self.part(id).map_or_else(|| id.to_string(), |t| t.name.clone());
        let mut changes = Vec::new();
        let mut copies = Vec::new();
        let routes = Routes::of(self);
        for id in parts {
            let routed = (self.output_with(&routes, *id), routes.sends(self.part(*id).context("no part")?));
            let mut t = (**self.part(*id).context("no part")?).clone();
            t.nest = None;
            t.clips = t
                .clips
                .iter()
                .filter_map(|c| placed_clip(c, -from, (0.0, to - from), c.id, &self.meta_times).map(Arc::new))
                .collect();
            t.map_curve_lanes(|l| placed_lane(l, &[(-from, 0.0, to - from)]));
            // A copy cut to the time is the project's own, not a part
            // folder outside that it refers to.
            t.origin = t.source.take().or(t.origin);
            changes.extend(cut_routes(&mut t, routed, &ids, (master_of_place, self.master.id), &name_of));
            copies.push(t);
        }
        let mut master = Part::new(self.master.id);
        master.name = "Master".into();
        let length = to - from;
        let map = map_over(&self.place_map(place), from, length);
        let mut project = self.made_of(name, master, copies, map);
        let (meta, sections, markings) = match place.and_then(|n| self.nest(n)) {
            Some(nest) => (&nest.meta, &nest.sections, &nest.markings),
            None => (&self.meta, &self.sections, &self.markings),
        };
        project.meta = meta.clone();
        project.sections = sections.clone();
        project.markings = markings.over(from, to, self.place_map(place).seconds(from));
        // A subproject keeps its key in its meta; the song in `key`.
        if place.is_some() {
            project.key = key_of(&mut project.meta).or_else(|| self.key.clone());
        }
        changes.extend(project.settle_routes());
        project.validate()?;
        Ok(Standalone { project, changes })
    }

    /// The place of the parts of a view: one for all, none a master.
    pub fn view_place(&self, parts: &[Id]) -> Result<Option<NestId>> {
        if parts.is_empty() {
            bail!("the view has no parts");
        }
        let mut place = None;
        for (i, id) in parts.iter().enumerate() {
            let t = self.part(*id).with_context(|| format!("no part {id}"))?;
            if self.is_root(*id) {
                bail!("{} is a master part: take a view without it", t.name);
            }
            if i > 0 && t.nest != place {
                bail!("the parts of the view are of two places: take a view of one");
            }
            place = t.nest;
        }
        Ok(place)
    }

    /// An error for the first clip of `parts` that crosses an edge of the
    /// time `from..to` and cannot be cut there: an audio or a looped clip.
    pub fn check_cuts(&self, parts: &[Id], from: f64, to: f64) -> Result<()> {
        let tempo = self.tempo_map();
        for t in parts.iter().filter_map(|id| self.part(*id)) {
            for c in t.clips.iter().filter(|c| c.start < to - EPS && c.start + c.length > from + EPS) {
                let crosses = c.start < from - EPS || c.start + c.length > to + EPS;
                let cuttable = !c.looped && matches!(c.content, ClipContent::Midi { .. } | ClipContent::Nest { .. });
                if crosses && !cuttable {
                    let at = if c.start < from - EPS { from } else { to };
                    bail!(
                        "the clip {} on {} goes over the edge at bar {}: an audio or looped clip cannot be cut there yet; cut it or move it first",
                        if c.name.is_empty() { "with no name" } else { &c.name },
                        t.name,
                        tempo.bar_of(at) + 1
                    );
                }
            }
        }
        Ok(())
    }
}

/// Cut the routes of a part copy `t` to parts not in `ids`: its output
/// goes to the master, and its sends, side-chains and output pairs there
/// go. A group that is not in `ids` is no longer its group. A route to
/// the first of `masters`, the master of its place, goes to the second,
/// the project's master.
/// Returns what changed, in words.
fn cut_routes(
    t: &mut Part,
    (output, mut sends): (Option<Id>, Vec<Send>),
    ids: &HashSet<Id>,
    (master, song): (Id, Id),
    name_of: &dyn Fn(Id) -> String,
) -> Vec<String> {
    let to_master = |id: Id| if id == master { song } else { id };
    let mut output = output.map(to_master).filter(|o| *o != song);
    sends.iter_mut().for_each(|s| s.target = to_master(s.target));
    let outside = |id: Id| id != song && !ids.contains(&id);
    let mut changes = Vec::new();
    if let Some(to) = output.filter(|o| outside(*o)) {
        changes.push(format!("{} played into {}: it plays into the master", t.name, name_of(to)));
        output = None;
    }
    for s in sends.iter().filter(|s| outside(s.target)) {
        changes.push(format!("the send of {} to {} is left out", t.name, name_of(s.target)));
    }
    sends.retain(|s| !outside(s.target));
    t.hold_routes(output, &sends);
    let part_name = t.name.clone();
    for d in t.devices_in_place_mut() {
        let listens = d.sidechain.filter(|s| outside(*s));
        let pairs: Vec<u32> = d.outputs.iter().filter(|(_, to)| outside(**to)).map(|(n, _)| *n).collect();
        if listens.is_none() && pairs.is_empty() {
            continue;
        }
        let d = Arc::make_mut(d);
        let device = d.name.clone().unwrap_or_else(|| d.kind.clone());
        if let Some(source) = listens {
            changes.push(format!("{device} on {} listened to {}: it has no side-chain", part_name, name_of(source)));
            d.sidechain = None;
        }
        for n in pairs {
            if let Some(to) = d.outputs.remove(&n) {
                changes.push(format!("output pair {n} of {device} on {} played into {}: it is left out", part_name, name_of(to)));
            }
        }
    }
    if t.parent.is_some_and(outside) {
        t.parent = None;
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::nest::fixtures::{add_nest, nest_clip, song};
    use crate::model::{Clip, KeyChange, Mark, Note, Notes, Send, TempoChange};
    use serde_json::json;

    fn names(p: &Project) -> Vec<&str> {
        p.parts.iter().map(|t| t.name.as_str()).collect()
    }

    #[test]
    fn a_nest_takes_the_tempo_of_its_first_block_its_master_is_the_master_and_the_nests_inside_go_along() {
        // The song places Bridge (10) at beat 8, where it slows to 90; Bridge
        // places Fill (20).
        let mut p = song(10);
        Arc::make_mut(&mut p.parts[0]).clips = vec![nest_clip(2, 10, 8.0, json!("master"))].into();
        add_nest(&mut p, 10, "Bridge", vec![nest_clip(5, 20, 0.0, json!("master"))]);
        add_nest(&mut p, 20, "Fill", Vec::new());
        p.tempo_changes = vec![TempoChange { beat: 8.0, bpm: 90.0, ramp: false }];
        p.refresh_tempo();
        p.validate().expect("a valid song");

        let made = p.nest_standalone(NestId(10)).expect("a project").project;

        assert_eq!(made.name, "Bridge");
        assert_eq!((made.tempo, made.tempo_changes.len()), (90.0, 0), "the song's tempo over the block");
        assert_eq!(made.master.id, p.master.id, "the master takes the id of the song's master");
        assert_eq!(names(&made), ["Keys", "Keys", "Master"], "its Keys, then Fill's parts");
        assert_eq!(made.parts[0].nest, None, "its parts are the song's");
        assert_eq!(made.nests.keys().copied().collect::<Vec<_>>(), [NestId(20)], "Fill stays a subproject");
    }

    #[test]
    fn a_view_cuts_its_clips_at_its_time_and_tells_each_route_out_of_it_that_it_cuts() {
        let note = |start: f64, id: u64| Note { start, length: 0.5, pitch: 60, velocity: crate::model::Velocity(90), meta: Map::new(), lyric: None, id, attr: None };
        let mut riff: Clip = serde_json::from_value(json!({
            "id": 10, "name": "riff", "start": 0.0, "length": 8.0, "muted": false,
            "content": { "kind": "midi", "notes": [] },
        }))
        .expect("a clip");
        riff.content = ClipContent::Midi { notes: Notes::from(vec![note(1.0, 1), note(5.0, 2)]), controls: Vec::new() };
        let mut bass = Part::new(1);
        bass.name = "Bass".into();
        bass.clips.push(Arc::new(riff));
        bass.hold_routes(None, &[Send { target: 2, level: -6.0, pre: false }]);
        let mut verb = Part::new(2);
        verb.name = "Verb".into();
        let mut p = Project { parts: vec![Arc::new(bass), Arc::new(verb)], ..Project::default() };
        p.settle_routes();
        p.markings.marks = vec![Mark { seconds: Some(2.5), ..Mark::new(1, 5.0) }, Mark::new(2, 9.0)];
        p.markings.key_changes = vec![KeyChange { beat: 6.0, key: "D minor".into() }];

        let made = p.view_standalone("Bridge", &[1], 4.0, 8.0).expect("a project");

        assert_eq!(names(&made.project), ["Bass"]);
        let bass = &made.project.parts[0];
        assert!(made.project.sends(bass.id()).is_empty(), "the send to Verb is cut");
        assert_eq!(made.changes, ["the send of Bass to Verb is left out"]);
        let clip = &bass.clips[0];
        assert_eq!((clip.start, clip.length), (0.0, 4.0), "the clip from the view's start");
        let ClipContent::Midi { notes, .. } = &clip.content else { panic!("a MIDI clip") };
        assert_eq!(notes.iter().map(|n| n.start).collect::<Vec<_>>(), [1.0], "the note at beat 5, now at 1");
        assert_eq!(p.sends(1).len(), 1, "the song keeps its send");
        let marks = &made.project.markings.marks;
        assert_eq!(marks.iter().map(|m| (m.id, m.beat, m.seconds)).collect::<Vec<_>>(), [(1, 1.0, Some(0.5))], "the mark in the time, 2 seconds earlier");
        assert_eq!(made.project.markings.key_changes, [KeyChange { beat: 2.0, key: "D minor".into() }]);
    }
}
