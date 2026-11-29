//! A project of its own made a nest of the song (`:import <folder>`;
//! `nest.md` 3.6, 4.3): the other way of `standalone.rs`.
//!
//! The nest refers to the project folder (`Nest::source`): the song keeps
//! no copy of it and reads it again when it opens. Each id of it (each
//! that `model/walk.rs` walks: parts, devices, clips, lanes, clip lanes,
//! takes, the nests inside) takes an id from the nest's own id on
//! (`id + 1 + the id in the folder`), so the same song and folder give
//! the same ids each time; a song clip that plays one part of the nest
//! (a stem) keeps naming it. The nests inside go along with the same
//! `source`: with the nest, they are one reference ([`Project::references`]),
//! and the first edit of any of them makes all of them the song's own.
//! The rack definitions of the folder come with the same shifted ids: the
//! linked racks of its parts name them. They are not merged with an equal
//! definition of the song: an instance follows its definition, so a merge
//! would let an edit of the song's rack change the nest.
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::{Nest, NestId, NestMeter, NestPlay, NestTempo};
use crate::model::linked::Defs;
use crate::model::racks::RackDef;
use crate::model::{Clip, ClipContent, Id, MASTER_ID, Project, SigChange, TempoChange, Part};

/// The length of a nest from a project that plays nothing: 8 bars of its
/// meter.
const EMPTY_BARS: i64 = 8;

/// The links of `sub`'s clips that a link of `song` has the name of,
/// renamed `<name>-<nest>`: two links of one name would share their notes.
fn rename_links(sub: &mut Project, song: &Project, nest: NestId) {
    let taken: HashSet<&str> = song
        .all_parts()
        .flat_map(|t| t.clips.iter().chain(&t.cues))
        .filter_map(|c| c.link.as_deref())
        .collect();
    for t in sub.parts.iter_mut() {
        if !t.clips.iter().chain(&t.cues).any(|c| c.link.as_deref().is_some_and(|l| taken.contains(l))) {
            continue;
        }
        let t = Arc::make_mut(t);
        for c in t.clips.iter_mut().chain(t.cues.iter_mut()) {
            if c.link.as_deref().is_some_and(|l| taken.contains(l)) {
                let c = Arc::make_mut(c);
                c.link = c.link.take().map(|l| format!("{l}-{nest}"));
            }
        }
    }
}

/// How long a nest of `sub` is: to the end of the bar where its last clip,
/// marker or region ends (an exported subproject keeps its regions), or 8
/// bars when it has none.
fn length_of(sub: &Project) -> f64 {
    let map = sub.tempo_map();
    let markers = sub.meta.get("markers").and_then(Value::as_array).into_iter().flatten();
    let marked = markers
        .filter_map(|m| Some(m.get("beat")?.as_f64()? + m.get("length").and_then(Value::as_f64).unwrap_or(0.0)))
        .fold(0.0, f64::max);
    let end = sub.end().max(marked);
    if end <= 0.0 {
        return map.bar_start(EMPTY_BARS);
    }
    let bar = map.bar_of(end - 1e-9) + 1;
    map.bar_start(bar)
}

impl Project {
    /// Make the project `sub` (read from the folder `source`) nest `id`
    /// of this project, named `name`, as the module says: its parts are
    /// the nest's, its master the nest's master, its markers, data, key
    /// and sections the nest's. It follows the song's tempo and keeps its own in
    /// `kept`, and it keeps its own meter. Nothing places it yet. The
    /// caller checks the project after.
    pub(crate) fn adopt(&mut self, mut sub: Project, id: NestId, name: &str, source: &Path) {
        sub.refresh_tempo();
        // Its ids from the nest's on; past every id of the song when one
        // of those is taken (the folder has more parts than when it came),
        // and the song's stems of the nest follow.
        let natural = id.0 + 1;
        let used: BTreeSet<Id> = self.own_ids().into_iter().collect();
        let base = if sub.own_ids().into_iter().any(|i| used.contains(&(i + natural))) {
            used.last().copied().unwrap_or(0).max(id.0) + 1
        } else {
            natural
        };
        if base != natural {
            self.move_stems(id, natural, base);
        }
        sub.ids_mut(&mut |_, id| *id += base);
        rename_links(&mut sub, self, id);
        let master = base + MASTER_ID;
        let nest = Nest {
            id,
            name: name.to_string(),
            length: length_of(&sub),
            tempo: NestTempo::Follow {
                kept: sub
                    .tempo_points()
                    .into_iter()
                    .map(|p| TempoChange { beat: p.beat, bpm: p.bpm, ramp: p.ramp })
                    .collect(),
            },
            meter: NestMeter::Own {
                changes: sub
                    .sig_points()
                    .into_iter()
                    .map(|s| SigChange { beat: s.beat, num: s.num, den: s.den })
                    .collect(),
            },
            master,
            kind: None,
            meta: {
                let mut meta = std::mem::take(&mut sub.meta);
                // A subproject keeps its key in its meta; the song in `key`.
                if let Some(key) = sub.key.take().filter(|k| Some(k) != self.key.as_ref()) {
                    meta.insert("key".into(), json!(key));
                }
                meta
            },
            source: Some(source.to_path_buf()),
            origin: None,
            sections: std::mem::take(&mut sub.sections),
        };
        for t in sub.parts.iter_mut() {
            let t = Arc::make_mut(t);
            if t.nest.is_none() {
                t.nest = Some(id);
                // In a nest, no output is its master.
                t.output = t.output.filter(|o| *o != master);
            }
        }
        let mut mix: Part = (*sub.master).clone();
        mix.nest = Some(id);
        mix.output = None;
        mix.sends.clear();
        self.parts.extend(sub.parts);
        self.parts.push(Arc::new(mix));
        self.racks.extend(std::mem::take(&mut sub.racks));
        for (inner, n) in sub.nests {
            let n = Nest { source: Some(source.to_path_buf()), origin: None, ..(*n).clone() };
            self.nests.insert(inner, Arc::new(n));
        }
        self.nests.insert(id, Arc::new(nest));
    }

    /// The song's clips that play one part of nest `id`: the parts that
    /// were numbered from `from` are now numbered from `to`.
    fn move_stems(&mut self, id: NestId, from: Id, to: Id) {
        for t in self.parts.iter_mut() {
            let stems = |c: &Clip| {
                matches!(c.content, ClipContent::Nest { nest, play: NestPlay::Part(_), .. } if nest == id)
            };
            if !t.clips.iter().any(|c| stems(c)) {
                continue;
            }
            for c in Arc::make_mut(t).clips.iter_mut() {
                if let ClipContent::Nest { nest, play: NestPlay::Part(part), .. } = &mut Arc::make_mut(c).content
                    && *nest == id
                    && *part >= from
                {
                    *part = *part - from + to;
                }
            }
        }
    }

    /// The nests that refer to a folder outside the project, each with
    /// the nests that came with it: by the one the others are inside
    /// (its reference's top), the nests of its reference, itself
    /// included. A nest inside is one of the same `source` that a nest of
    /// the reference places.
    pub(crate) fn references(&self) -> BTreeMap<NestId, BTreeSet<NestId>> {
        let held = self.nests_held();
        let source_of = |id: &NestId| self.nest(*id).and_then(|n| n.source.as_ref());
        // A nest of a reference that a nest of the same reference places
        // is not a top.
        let inner: BTreeSet<NestId> = held
            .iter()
            .filter_map(|(place, nests)| Some((source_of(place.as_ref()?)?, nests)))
            .flat_map(|(source, nests)| nests.iter().filter(move |n| source_of(n) == Some(source)).copied())
            .collect();
        let mut out = BTreeMap::new();
        for (id, nest) in &self.nests {
            let Some(source) = &nest.source else {
                continue;
            };
            if inner.contains(id) {
                continue;
            }
            let mut group = BTreeSet::new();
            let mut stack = vec![*id];
            while let Some(at) = stack.pop() {
                if group.insert(at) {
                    let below = held.get(&Some(at)).into_iter().flatten();
                    stack.extend(below.filter(|n| source_of(n) == Some(source)).copied());
                }
            }
            out.insert(*id, group);
        }
        out
    }

    /// The rack definitions that the song's file keeps: all but those that
    /// only the parts that refer to a folder, or of a nest that refers to one, link. The folder
    /// holds those, and [`Project::adopt`] makes them again when the song
    /// opens.
    pub(crate) fn racks_of_the_song(&self) -> Defs<RackDef> {
        let used = self.nests_in_use();
        let by_reference = |t: &&Arc<Part>| {
            t.source.is_some()
                || t.nest.is_some_and(|n| used.contains(&n) && self.nest(n).is_some_and(|nest| nest.source.is_some()))
        };
        let (referenced, others): (Vec<_>, Vec<_>) = self.all_parts().partition(by_reference);
        let owned = self.racks_linked_by(others.iter().map(|t| &***t));
        let theirs = self.racks_linked_by(referenced.iter().map(|t| &***t));
        let mut out = Defs::default();
        for def in self.racks.iter() {
            if owned.get(def.id).is_some() || theirs.get(def.id).is_none() {
                out.push((**def).clone());
            }
        }
        out
    }

    /// Make the nests `group` (a reference, as [`Project::references`]
    /// gives it) the project's own: each keeps where it came from in
    /// `origin`.
    pub(crate) fn own_reference(&mut self, group: &BTreeSet<NestId>) {
        for id in group {
            if let Some(nest) = self.nest_mut(*id)
                && nest.source.is_some()
            {
                nest.origin = nest.source.take();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::nest::tests::{add_amp_with_a_rack, add_nest, nest_clip, song};
    use crate::model::Send;
    use crate::model::sections::RelPath;
    use std::path::PathBuf;

    /// A project of its own: Keys and Verb (Keys sends to Verb) and a
    /// nest Fill inside, at 90 bpm in 3/4.
    fn library() -> Project {
        let mut p = Project::default();
        let mut keys = Part::new(1);
        keys.name = "Keys".into();
        keys.sends.push(Send { target: 2, level: -6.0, pre: false });
        keys.clips.push(nest_clip(3, 10, 0.0, json!("master")));
        let mut verb = Part::new(2);
        verb.name = "Verb".into();
        p.parts.push(Arc::new(keys));
        p.parts.push(Arc::new(verb));
        add_nest(&mut p, 10, "Fill", Vec::new());
        p.tempo = 90.0;
        (p.sig_num, p.sig_den) = (3, 4);
        p.refresh_tempo();
        p.validate().expect("a valid library project");
        p
    }

    /// `library` with the part Amp that `add_amp_with_a_rack` makes.
    fn library_with_a_rack() -> Project {
        let mut p = library();
        add_amp_with_a_rack(&mut p);
        p
    }

    #[test]
    fn the_linked_rack_of_a_part_comes_with_its_definition_and_shifted_ids() {
        let mut p = song(50);
        p.adopt(library_with_a_rack(), NestId(50), "Bridge", Path::new("/lib/bridge"));
        p.validate().expect("a valid song");
        let amp = p.part(55).expect("Amp is the folder's 4 from the nest's id on");
        let chain = amp.chain.as_ref().expect("its chain");
        let (_, of) = chain.root.linked_racks()[0];
        let def = p.rack(of).expect("the definition the chain links");
        assert_eq!(p.racks.iter().count(), 1, "one definition");
        assert_eq!(def.name, "Glue");
        let own = |id: u64| p.own_ids().iter().filter(|i| **i == id).count();
        assert_eq!(own(def.id.get()), 1, "no other id is the definition's");
        assert!(def.id.get() > 50, "the definition's id is shifted: {}", def.id);
    }

    #[test]
    fn two_folders_with_a_rack_each_have_a_definition_of_their_own() {
        let mut p = song(50);
        p.adopt(library_with_a_rack(), NestId(50), "Bridge", Path::new("/lib/bridge"));
        p.adopt(library_with_a_rack(), NestId(80), "Verse", Path::new("/lib/verse"));
        p.validate().expect("a valid song");
        let linked: BTreeSet<u64> = p
            .all_parts()
            .filter_map(|t| t.chain.as_ref())
            .flat_map(|c| c.root.linked_racks())
            .map(|(_, of)| of.get())
            .collect();
        let defined: BTreeSet<u64> = p.racks.iter().map(|r| r.id.get()).collect();
        assert_eq!(defined.len(), 2, "two definitions");
        assert_eq!(linked, defined, "each part links its own folder's definition");
    }

    #[test]
    fn a_nest_made_standalone_again_takes_the_racks_its_parts_link() {
        let mut p = song(50);
        p.adopt(library_with_a_rack(), NestId(50), "Bridge", Path::new("/lib/bridge"));
        let out = p.nest_standalone(NestId(50)).expect("a standalone project");
        assert_eq!(out.project.racks.iter().count(), 1, "its rack goes with it");
        out.project.validate().expect("a valid project");
    }

    #[test]
    fn a_project_made_a_nest_keeps_its_sections_in_the_nest_and_gives_them_back_standalone() {
        let mut lib = library();
        let path = RelPath::parse("ext/score/state.bin").expect("a section path");
        lib.sections.set(path.clone(), Some(Arc::from(&[0u8, 255, 10][..])));
        let mut p = song(50);
        p.adopt(lib, NestId(50), "Bridge", Path::new("/lib/bridge"));
        assert!(p.sections.is_empty(), "the song's own sections stay its own");
        let kept = p.nest(NestId(50)).expect("Bridge").sections.clone();
        assert_eq!(kept.get(&path).map(|b| b.to_vec()), Some(vec![0, 255, 10]));
        let json: Project = serde_json::from_value(serde_json::to_value(&p).expect("JSON")).expect("read back");
        assert_eq!(json.nest(NestId(50)).map(|n| &n.sections), Some(&kept), "a project in one file keeps them");
        let out = p.nest_standalone(NestId(50)).expect("a standalone project");
        assert_eq!(out.project.sections, kept, "the project of the nest has them");
    }

    #[test]
    fn a_chain_that_links_a_rack_the_project_does_not_have_is_refused() {
        let mut p = song(50);
        p.adopt(library_with_a_rack(), NestId(50), "Bridge", Path::new("/lib/bridge"));
        p.racks = Default::default();
        let message = format!("{:#}", p.validate().expect_err("a missing definition"));
        assert!(message.contains("which the project does not have"), "{message}");
    }

    #[test]
    fn a_project_becomes_a_nest_with_ids_from_its_own_and_its_routes_inside() {
        let mut p = song(50);
        let folder = PathBuf::from("/lib/bridge");
        p.adopt(library(), NestId(50), "Bridge", &folder);
        p.validate().expect("a valid song");
        let nest = p.nest(NestId(50)).expect("Bridge");
        assert_eq!(nest.master, 51, "the master is the folder's 0 from the nest's id on");
        assert_eq!(nest.source.as_deref(), Some(folder.as_path()));
        assert_eq!(nest.meter, NestMeter::Own { changes: vec![SigChange { beat: 0.0, num: 3, den: 4 }] });
        assert!(matches!(&nest.tempo, NestTempo::Follow { kept } if kept[0].bpm == 90.0));
        let keys = p.part(52).expect("Keys is the folder's 1");
        assert_eq!((keys.nest, keys.sends[0].target), (Some(NestId(50)), 53), "its send follows Verb");
        let fill = p.nest(NestId(61)).expect("Fill is the folder's 10");
        assert_eq!(fill.source.as_deref(), Some(folder.as_path()), "the nest inside came with it");
        assert_eq!(p.references(), BTreeMap::from([(NestId(50), BTreeSet::from([NestId(50), NestId(61)]))]));
    }

    #[test]
    fn a_folder_that_grew_into_the_songs_ids_takes_ids_after_them_and_the_stems_follow() {
        let mut p = song(50);
        // The song plays Keys (the folder's 1) as a stem, and took id 53.
        Arc::make_mut(&mut p.parts[0]).clips.push(nest_clip(53, 50, 0.0, json!({ "part": 52 })));
        p.adopt(library(), NestId(50), "Bridge", Path::new("/lib/bridge"));
        p.validate().expect("a valid song");
        let stem = p.clip(53).expect("the stem");
        let ClipContent::Nest { play: NestPlay::Part(part), .. } = stem.content else {
            panic!("a stem");
        };
        assert_eq!(p.part(part).map(|t| t.name.as_str()), Some("Keys"), "the stem still plays Keys");
    }

    #[test]
    fn a_folder_whose_lanes_would_take_ids_of_the_song_takes_ids_after_them() {
        let mut lib = library();
        lib.fit_lanes(None, &mut 20);
        let mut p = song(50);
        Arc::make_mut(&mut p.parts[0]).clips.push(nest_clip(71, 50, 4.0, json!("master")));
        p.adopt(lib, NestId(50), "Bridge", Path::new("/lib/bridge"));
        p.validate().expect("a valid song");
        let keys = p.all_parts().find(|t| t.name == "Keys").expect("Keys");
        let lane = &keys.clip_lanes[0];
        assert!(lane.id.get() > 71, "the lane takes an id after the song's: {}", lane.id);
        assert_eq!(keys.clips[0].take, Some(lane.active), "its clip is on its take");
    }

    #[test]
    fn owning_a_reference_owns_the_nests_inside_and_keeps_the_path() {
        let mut p = song(50);
        p.adopt(library(), NestId(50), "Bridge", Path::new("/lib/bridge"));
        let group = p.references()[&NestId(50)].clone();
        p.own_reference(&group);
        assert!(p.references().is_empty());
        for id in group {
            let nest = p.nest(id).expect("a nest");
            assert_eq!((nest.source.as_deref(), nest.origin.as_deref()), (None, Some(Path::new("/lib/bridge"))));
        }
    }
}
