//! Nests (subprojects): make one, read one, change one. Each change is one
//! undo step. The model and its rules are in `model/nest.rs`; the files in
//! `folder/nests.rs`.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::Document;
use super::values::{de, de_list, de_meta, holds};
use crate::words::from_word;
use crate::model::graph::{Inserts, moved_node, owner_of};
use crate::model::{
    Clip, ClipContent, DeviceInst, Id, Lane, Markings, Nest, NestId, NestMeter, NestPlay, NestTempo, Target, Part,
};

/// The length of a nest made with none: 8 bars of 4/4.
const DEFAULT_LENGTH: f64 = 32.0;

/// What `paw.api.nest_add` takes.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct NestOpts {
    pub name: Option<String>,
    /// Beats; 32 when absent.
    pub length: Option<f64>,
    pub tempo: Option<NestTempo>,
    pub meter: Option<NestMeter>,
    pub kind: Option<String>,
    pub meta: Option<Value>,
}

/// A field of a nest that [`Document::nest_set`] changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum NestField {
    Name,
    Length,
    Tempo,
    Meter,
    Kind,
    Meta,
    Marks,
    Regions,
    KeyChanges,
}

impl std::str::FromStr for NestField {
    type Err = anyhow::Error;

    fn from_str(key: &str) -> Result<Self> {
        from_word(key).with_context(|| format!("subprojects have no settable field `{key}`"))
    }
}

impl NestField {
    fn set(self, nest: &mut Nest, key: &str, value: Value) -> Result<()> {
        match self {
            Self::Name => nest.name = de::<String>(key, value)?.trim().to_string(),
            Self::Length => nest.length = de(key, value)?,
            Self::Tempo => nest.tempo = de(key, value)?,
            Self::Meter => nest.meter = de(key, value)?,
            Self::Kind => nest.kind = de(key, value)?,
            Self::Meta => nest.meta = de_meta(key, value)?,
            Self::Marks => nest.markings.marks = de_list(key, value)?,
            Self::Regions => nest.markings.regions = de_list(key, value)?,
            Self::KeyChanges => nest.markings.key_changes = de_list(key, value)?,
        }
        Ok(())
    }
}

impl Document {
    /// Make a nest with its master part and no other part. Returns its id.
    pub(crate) fn nest_add(&mut self, opts: NestOpts) -> Result<NestId> {
        let id = NestId(self.new_id());
        let master = self.new_id();
        let name = match opts.name.as_deref().map(str::trim) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => format!("Nest {}", self.project.nests.len() + 1),
        };
        let nest = Nest {
            id,
            name,
            length: opts.length.unwrap_or(DEFAULT_LENGTH),
            tempo: opts.tempo.unwrap_or_default(),
            meter: opts.meter.unwrap_or_default(),
            master,
            kind: opts.kind,
            markings: Markings::default(),
            meta: opts.meta.map_or_else(|| Ok(Map::new()), |m| de_meta("meta", m))?,
            source: None,
            origin: None,
            sections: Default::default(),
        };
        let mut part = Part::new(master);
        part.name = "Master".into();
        part.nest = Some(id);
        let mut candidate = self.project.clone();
        candidate.parts.push(Arc::new(part));
        candidate.nests.insert(id, Arc::new(nest));
        crate::model::check_nest(&candidate, id, &candidate.nests[&id])?;
        self.edit(|p| {
            *p = candidate;
            Ok(id)
        })
    }

    /// A nest as a table: its fields, `parts` (its parts in order, without
    /// the master) and `used` (whether the song plays it). `meta` and the
    /// lists of its marks, regions and key changes are there when empty.
    pub(crate) fn nest_view(&self, id: NestId) -> Result<Value> {
        let nest = self
            .project
            .nest(id)
            .with_context(|| format!("no subproject {id}"))?;
        let parts: Vec<Id> = self
            .project
            .nest_parts(id)
            .map(|t| t.id())
            .filter(|t| *t != nest.master)
            .collect();
        let mut view = serde_json::to_value(&**nest)?;
        let map = view.as_object_mut().context("a subproject")?;
        map.remove("sections");
        map.insert("parts".into(), json!(parts));
        map.insert("used".into(), json!(self.project.nests_in_use().contains(&id)));
        map.entry("meta").or_insert_with(|| json!({}));
        for list in ["marks", "regions", "key_changes"] {
            map.entry(list).or_insert_with(|| json!([]));
        }
        Ok(view)
    }

    /// One field of a nest's own (not `parts` or `used`): quicker than
    /// [`Document::nest_view`], which looks at every clip.
    pub(crate) fn nest_field(&self, id: NestId, key: &str) -> Result<Value> {
        let nest = self
            .project
            .nest(id)
            .with_context(|| format!("no subproject {id}"))?;
        Ok(match key {
            "name" => json!(nest.name),
            "length" => json!(nest.length),
            "master" => json!(nest.master),
            _ => serde_json::to_value(&**nest)?
                .get(key)
                .cloned()
                .unwrap_or(Value::Null),
        })
    }

    /// The seconds from beat 0 of nest `id` to its beat `beat`, in the map
    /// of the nest as its first block plays it: the time that a held mark
    /// of the nest keeps.
    pub(crate) fn nest_held_seconds(&self, id: NestId, beat: f64) -> Result<f64> {
        let nest = self
            .project
            .nest(id)
            .with_context(|| format!("no subproject {id}"))?;
        Ok(self.project.played_map(nest).seconds(beat))
    }

    /// The ids of the nests, in the order they were made.
    pub(crate) fn nest_list(&self) -> Vec<NestId> {
        self.project.nests.keys().copied().collect()
    }

    /// Change one field of a nest. A value that is as it was is no change.
    /// A new tempo keeps the song's blocks of the nest on the beats of the
    /// nest they play: their length in the song follows it. A mark of the
    /// nest that holds a time gets its beat in the new tempo, and so does a
    /// held mark of a nest that follows the tempo of the place it plays in.
    /// A list of marks that the change gives puts each mark with a time on
    /// the beat of that time.
    pub(crate) fn nest_set(&mut self, id: NestId, key: &str, value: Value) -> Result<()> {
        if holds(&self.nest_view(id), key, &value) {
            return Ok(());
        }
        let field: NestField = key.parse()?;
        let was = self
            .project
            .nest(id)
            .with_context(|| format!("no subproject {id}"))?
            .clone();
        let mut nest = (*was).clone();
        field.set(&mut nest, key, value)?;
        crate::model::check_nest(&self.project, id, &nest)?;
        self.edit(|p| {
            p.nests.insert(id, Arc::new(nest));
            match field {
                NestField::Tempo => {
                    p.fit_blocks(id, &was);
                    p.hold_nest_marks(|n| n.id == id || !n.has_own_tempo());
                }
                NestField::Marks => p.hold_nest_marks(|n| n.id == id),
                NestField::Name
                | NestField::Length
                | NestField::Meter
                | NestField::Kind
                | NestField::Meta
                | NestField::Regions
                | NestField::KeyChanges => {}
            }
            Ok(())
        })
    }
}

/// Two blocks are one instance of a nest when they place it at the same
/// start, for the same length, from the same beat of it (the stems of one
/// block are one instance).
fn same_instance(a: &Clip, b: &Clip) -> bool {
    let offset = |c: &Clip| match &c.content {
        ClipContent::Nest { offset, .. } => *offset,
        _ => 0.0,
    };
    (a.start - b.start).abs() < 1e-9 && (a.length - b.length).abs() < 1e-9 && (offset(a) - offset(b)).abs() < 1e-9
}

impl Document {
    /// Make the instance of block `clip` a nest of its own (FL Studio's
    /// "make unique"): a copy of its nest, its parts, devices, lanes and
    /// clips with new ids, named `Ballad 2`. The block, and the stems of
    /// the same instance, then place the copy. The marks of the copy have
    /// no uppercase letter: the held nest keeps each. One undo step.
    /// Returns the copy's id.
    pub(crate) fn nest_unique(&mut self, clip: Id) -> Result<NestId> {
        let p = &self.project;
        let block = p.clip(clip).with_context(|| format!("no clip {clip}"))?.clone();
        let ClipContent::Nest { nest: old, .. } = &block.content else {
            bail!("not a block of a subproject: put the cursor on one");
        };
        let old = *old;
        let held = p.nest(old).context("its subproject is gone")?.clone();
        // The clips of this instance, and whether another instance plays it.
        let mut ours = Vec::new();
        let mut others = 0;
        for t in p.all_parts() {
            for c in t.clips.iter().chain(&t.cues) {
                if matches!(&c.content, ClipContent::Nest { nest, .. } if *nest == old) {
                    if same_instance(c, &block) {
                        ours.push(c.id);
                    } else {
                        others += 1;
                    }
                }
            }
        }
        if others == 0 {
            bail!("{} has one block: it is a subproject of its own already", held.name);
        }
        // The held subproject has its name, so the copy is `Verse 2` or after.
        let names: BTreeSet<&str> = p.nests.values().map(|n| n.name.as_str()).collect();
        let name = crate::names::free(|n| names.contains(n), &held.name, "", crate::names::Scheme::Space);
        // New ids for the parts first: their routes point at each other.
        let id = NestId(self.new_id());
        let sources: Vec<Arc<Part>> = self.project.nest_parts(old).cloned().collect();
        let mut ids: HashMap<Id, Id> = HashMap::new();
        for t in &sources {
            let made = self.new_id();
            ids.insert(t.id(), made);
        }
        let copies: Vec<Arc<Part>> = sources.iter().map(|t| Arc::new(self.copy_part(t, id, &ids))).collect();
        let mut nest = Nest {
            id,
            name,
            master: ids[&held.master],
            source: None,
            origin: held.source.clone().or_else(|| held.origin.clone()),
            ..(*held).clone()
        };
        for mark in &mut nest.markings.marks {
            mark.letter = mark.letter.filter(|l| !l.is_uppercase());
            mark.part = mark.part.map(|part| ids.get(&part).copied().unwrap_or(part));
        }
        let mut candidate = self.project.clone();
        candidate.parts.extend(copies);
        candidate.nests.insert(id, Arc::new(nest));
        for t in candidate.parts.iter_mut() {
            if !t.clips.iter().chain(&t.cues).any(|c| ours.contains(&c.id)) {
                continue;
            }
            let t = Arc::make_mut(t);
            for c in t.clips.iter_mut().chain(t.cues.iter_mut()).filter(|c| ours.contains(&c.id)) {
                if let ClipContent::Nest { nest, play, .. } = &mut Arc::make_mut(c).content {
                    *nest = id;
                    if let NestPlay::Part(part) = play {
                        *part = ids.get(part).copied().unwrap_or(*part);
                    }
                }
            }
        }
        candidate.validate()?;
        self.edit(|p| {
            *p = candidate;
            Ok(id)
        })
    }

    /// Copies of a part's devices and lanes, with new ids: a lane of a
    /// device follows its copy, and the side-chains and output pairs of the
    /// devices go to the parts `parts` names (by old id), else stay.
    pub(crate) fn copy_devices_and_lanes(&mut self, t: &Part, parts: &HashMap<Id, Id>) -> (Vec<Arc<DeviceInst>>, Vec<(Lane, Target)>) {
        let part = |id: Id| parts.get(&id).copied().unwrap_or(id);
        let mut ids: HashMap<Id, Id> = HashMap::new();
        let devices = t
            .devices()
            .iter()
            .map(|d| {
                let made = DeviceInst {
                    id: self.new_id(),
                    sidechain: d.sidechain.map(part),
                    outputs: d.outputs.iter().map(|(k, o)| (*k, part(*o))).collect(),
                    ..(**d).clone()
                };
                ids.insert(d.id, made.id);
                Arc::new(made)
            })
            .collect();
        let device = |id: Id| ids.get(&id).copied().unwrap_or(id);
        let lanes = t
            .targeted_lanes()
            .map(|(l, target)| {
                let target = match target {
                    Target::Param { device: d, param } => Target::Param { device: device(d), param },
                    Target::State { device: d } => Target::State { device: device(d) },
                    other => other,
                };
                (Lane { id: self.new_id(), ..(**l).clone() }, target)
            })
            .collect();
        (devices, lanes)
    }

    /// A copy of a nest's part for the nest `nest`, with the new part ids
    /// `ids` (by old id), and new ids for its devices, lanes, clip lanes,
    /// takes and clips. Its routes to parts of the nest follow the copies.
    fn copy_part(&mut self, t: &Part, nest: NestId, ids: &HashMap<Id, Id>) -> Part {
        let map = |id: Id| ids.get(&id).copied().unwrap_or(id);
        let mut copy = t.clone();
        copy.set_id(map(t.id()));
        copy.nest = Some(nest);
        for node in copy.outside_ends_mut() {
            let owner = owner_of(*node);
            *node = moved_node(*node, owner, map(owner));
        }
        let (devices, lanes) = self.copy_devices_and_lanes(t, ids);
        let chain = t.chain().map(|g| Arc::new(self.copy_chain(g, t.devices(), &devices)));
        if let Some(strip) = copy.strip_mut() {
            strip.inserts = Inserts { devices, chain };
        }
        copy.retain_lanes(|_, _| false);
        for (lane, target) in lanes {
            copy.add_lane(lane, &target);
        }
        copy.clips = t.clips.iter().map(|c| Arc::new(Clip { id: self.new_id(), ..(**c).clone() })).collect();
        copy.cues = t.cues.iter().map(|c| Arc::new(Clip { id: self.new_id(), ..(**c).clone() })).collect();
        copy.renew_lanes(&mut || self.new_id());
        copy.parent = t.parent.map(map);
        copy.source = None;
        copy.origin = t.source.clone().or_else(|| t.origin.clone());
        copy
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::clock::ScheduleTime;
    use crate::model::nest::tests::{add_nest, nest_clip};
    use crate::model::{Mark, Project, TempoChange};

    const BRIDGE: NestId = NestId(10);

    /// A song at 120 bpm, and at 60 bpm from beat 8, where it places
    /// Bridge with `tempo`. Bridge has a mark that holds 2 seconds at its
    /// beat 4 and a mark with no time at its beat 6.
    fn song_with_bridge(tempo: Value) -> Document {
        let mut song = Project::default();
        let mut row = Part::new(1);
        row.clips.push(nest_clip(2, BRIDGE.0, 8.0, json!("master")));
        song.parts.push(Arc::new(row));
        add_nest(&mut song, BRIDGE.0, "Bridge", Vec::new());
        song.tempo_changes = vec![TempoChange { beat: 8.0, bpm: 60.0, ramp: false }];
        song.refresh_tempo();
        let bridge = Arc::make_mut(song.nests.get_mut(&BRIDGE).expect("Bridge"));
        bridge.tempo = serde_json::from_value(tempo).expect("a tempo of a nest");
        bridge.markings.marks = vec![Mark { seconds: Some(2.0), ..Mark::new(1, 4.0) }, Mark::new(2, 6.0)];
        let mut doc = Document::default();
        doc.edit(|p| {
            *p = song;
            Ok(())
        })
        .expect("the song");
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        doc
    }

    fn own(bpm: f64) -> Value {
        json!({ "mode": "own", "points": [{ "beat": 0.0, "bpm": bpm }] })
    }

    /// The beats of Bridge's marks, to a millionth of a beat.
    fn beats(doc: &Document) -> Vec<f64> {
        let marks = &doc.project.nests[&BRIDGE].markings.marks;
        marks.iter().map(|m| (m.beat * 1e6).round() / 1e6).collect()
    }

    #[test]
    fn a_new_tempo_of_a_nest_keeps_the_seconds_of_its_held_marks_and_the_beats_of_the_others() {
        let mut doc = song_with_bridge(own(120.0));

        doc.nest_set(BRIDGE, "tempo", own(60.0)).expect("a slower tempo");
        assert_eq!(beats(&doc), [2.0, 6.0], "2 seconds at 60 bpm is beat 2, and the mark with no time stays");
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        assert!(doc.undo());
        assert_eq!(beats(&doc), [4.0, 6.0], "one undo step puts the mark back");

        doc.nest_set(BRIDGE, "tempo", json!({ "mode": "follow" })).expect("the song's tempo");
        assert_eq!(beats(&doc), [2.0, 6.0], "the song plays Bridge at 60 bpm from its block at beat 8");
    }

    #[test]
    fn a_new_tempo_of_the_song_moves_the_held_marks_of_a_nest_that_follows_it_only() {
        for (tempo, want) in [(json!({ "mode": "follow" }), [1.0, 6.0]), (own(120.0), [4.0, 6.0])] {
            let mut doc = song_with_bridge(tempo.clone());
            doc.nest_set(BRIDGE, "marks", json!([{ "id": 1, "beat": 0.0, "seconds": 2.0 }, { "id": 2, "beat": 6.0 }])).expect("the marks");

            doc.tempo_set(8.0, 30.0, None).expect("a slower song");

            assert_eq!(beats(&doc), want, "Bridge with the tempo {tempo}");
        }
    }
}
