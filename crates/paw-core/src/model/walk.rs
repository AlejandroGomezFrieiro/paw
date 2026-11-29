//! One walk of every id of a part and of every reference to one.
//!
//! The ids of parts, devices, chain nodes, automation lanes, clips, clip
//! lanes, takes and nests are in the project's one space of ids. Each
//! piece of code that counts, checks, moves or renews ids walks them here,
//! so a new id field is one change of [`walk_part!`]. The one exception is
//! `renumber` in `session/folder.rs`, which works on the text of a
//! `part.json` before its clips' files are read; a test there checks it
//! against this walk.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Chain, ClipContent, Id, NestPlay, Part, Project, Target};

/// The kind of thing that an id names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum IdKind {
    Part,
    Device,
    /// A node of a chain: a split, a branch, a macro, or a device in its
    /// place, so the same number as the device.
    Node,
    /// An automation lane.
    Lane,
    Clip,
    ClipLane,
    Take,
    Nest,
}

/// One id field: the kind it names, and whether the thing that holds the
/// field is the thing (`own`) or refers to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct IdField {
    pub kind: IdKind,
    pub own: bool,
}

const fn own(kind: IdKind) -> IdField {
    IdField { kind, own: true }
}

const fn to(kind: IdKind) -> IdField {
    IdField { kind, own: false }
}

macro_rules! by_mut {
    ($e:expr) => {
        &mut $e
    };
}

macro_rules! by_ref {
    ($e:expr) => {
        &$e
    };
}

macro_rules! arc_mut {
    ($e:expr) => {
        Arc::make_mut($e)
    };
}

macro_rules! arc_ref {
    ($e:expr) => {
        &**$e
    };
}

/// The walk of [`Part::ids_mut`] and [`Part::ids`], written once: `$r`
/// borrows a field, `$arc` opens an `Arc`, `$iter`, `$opt`, `$values` and
/// `$raw` are the methods of the mode, and `$meta` and `$chain` walk the
/// VCAs of the part's data and its chain.
macro_rules! walk_part {
    ($t:expr, $f:expr, $r:ident, $arc:ident, $iter:ident, $opt:ident, $values:ident, $raw:ident, $meta:path, $chain:path) => {{
        let t = $t;
        let f = $f;
        f(own(IdKind::Part), $r!(t.id));
        if let Some(o) = t.output.$opt() {
            f(to(IdKind::Part), o);
        }
        if let Some(n) = t.nest.$opt() {
            f(to(IdKind::Nest), $r!(n.0));
        }
        for s in t.sends.$iter() {
            f(to(IdKind::Part), $r!(s.target));
        }
        if let Some(p) = t.parent.$opt() {
            f(to(IdKind::Part), p);
        }
        $meta($r!(t.meta), f);
        for d in t.devices.$iter() {
            let d = $arc!(d);
            f(own(IdKind::Device), $r!(d.id));
            if let Some(s) = d.sidechain.$opt() {
                f(to(IdKind::Part), s);
            }
            for o in d.outputs.$values() {
                f(to(IdKind::Part), o);
            }
        }
        $chain($r!(t.chain), f);
        for l in t.lanes.$iter() {
            let l = $arc!(l);
            f(own(IdKind::Lane), $r!(l.id));
            if let Target::Param { device, .. } | Target::State { device } = $r!(l.target) {
                f(to(IdKind::Device), device);
            }
        }
        for l in t.clip_lanes.$iter() {
            let l = $arc!(l);
            f(own(IdKind::ClipLane), l.id.$raw());
            f(to(IdKind::Take), l.active.$raw());
            for take in l.takes.$iter() {
                f(own(IdKind::Take), take.id.$raw());
            }
        }
        for c in t.clips.$iter().chain(t.cues.$iter()) {
            let c = $arc!(c);
            f(own(IdKind::Clip), $r!(c.id));
            if let Some(take) = c.take.$opt() {
                f(to(IdKind::Take), take.$raw());
            }
            if let ClipContent::Nest { nest, play, .. } = $r!(c.content) {
                f(to(IdKind::Nest), $r!(nest.0));
                if let NestPlay::Part(part) = play {
                    f(to(IdKind::Part), part);
                }
            }
        }
    }};
}

fn vcas_mut(meta: &mut Map<String, Value>, f: &mut impl FnMut(IdField, &mut Id)) {
    for v in meta.get_mut("vcas").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(mut id) = v.as_u64() {
            f(to(IdKind::Part), &mut id);
            *v = json!(id);
        }
    }
}

fn vcas_ref(meta: &Map<String, Value>, f: &mut impl FnMut(IdField, &Id)) {
    for v in meta.get("vcas").and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = v.as_u64() {
            f(to(IdKind::Part), &id);
        }
    }
}

fn chain_mut(chain: &mut Option<Arc<Chain>>, f: &mut impl FnMut(IdField, &mut Id)) {
    if let Some(chain) = chain {
        Arc::make_mut(chain).map_ids(&mut |node| {
            let mut id = node.get();
            f(to(IdKind::Node), &mut id);
            id.into()
        });
    }
}

fn chain_ref(chain: &Option<Arc<Chain>>, f: &mut impl FnMut(IdField, &Id)) {
    if let Some(chain) = chain {
        (**chain).clone().map_ids(&mut |node| {
            f(to(IdKind::Node), &node.get());
            node
        });
    }
}

impl Part {
    /// Give `f` each id field of the part, to change: its own ids and its
    /// references to ids, its devices', chain's, lanes', clip lanes',
    /// takes', clips' and cues'. Each `Arc` it passes is made the part's
    /// own.
    pub(crate) fn ids_mut(&mut self, f: &mut impl FnMut(IdField, &mut Id)) {
        walk_part!(self, f, by_mut, arc_mut, iter_mut, as_mut, values_mut, raw_mut, vcas_mut, chain_mut);
    }

    /// Give `f` each id field of the part, as [`Part::ids_mut`] does,
    /// to read.
    pub(crate) fn ids(&self, f: &mut impl FnMut(IdField, Id)) {
        let f = &mut |field, id: &Id| f(field, *id);
        walk_part!(self, f, by_ref, arc_ref, iter, as_ref, values, raw, vcas_ref, chain_ref);
    }

    /// Give each own id of a kind that `renew` takes a new id from
    /// `next_id`, and move each reference of the part to it.
    pub(crate) fn renew_ids(&mut self, renew: impl Fn(IdKind) -> bool, next_id: &mut impl FnMut() -> Id) {
        let mut moved: HashMap<(IdKind, Id), Id> = HashMap::new();
        self.ids_mut(&mut |field, id| {
            if field.own && renew(field.kind) {
                let new = next_id();
                moved.insert((field.kind, *id), new);
                *id = new;
            }
        });
        self.ids_mut(&mut |field, id| {
            if !field.own
                && let Some(&new) = moved.get(&(field.kind, *id))
            {
                *id = new;
            }
        });
    }
}

impl Project {
    /// Give `f` each id field of every part and of every nest (its id and
    /// its master), to read.
    pub(crate) fn ids(&self, f: &mut impl FnMut(IdField, Id)) {
        for part in self.all_parts() {
            part.ids(f);
        }
        for nest in self.nests.values() {
            f(own(IdKind::Nest), nest.id.0);
            f(to(IdKind::Part), nest.master);
        }
    }

    /// Give `f` each id field of every part and of every nest, to change.
    pub(crate) fn ids_mut(&mut self, f: &mut impl FnMut(IdField, &mut Id)) {
        for part in self.parts.iter_mut().chain(std::iter::once(&mut self.master)) {
            Arc::make_mut(part).ids_mut(f);
        }
        self.nests = std::mem::take(&mut self.nests)
            .into_values()
            .map(|nest| {
                let mut nest = (*nest).clone();
                f(own(IdKind::Nest), &mut nest.id.0);
                f(to(IdKind::Part), &mut nest.master);
                (nest.id, Arc::new(nest))
            })
            .collect();
    }

    /// Every own id of the project: of parts, devices, automation lanes,
    /// clips, clip lanes, takes and nests.
    pub(crate) fn own_ids(&self) -> Vec<Id> {
        let mut out = Vec::new();
        self.ids(&mut |field, id| {
            if field.own {
                out.push(id);
            }
        });
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::model::{Clip, ClipLane, DeviceInst, Lane, MASTER_ID, NestId, Send};
    use crate::model::ids::{DeviceId, LaneId, NodeId, TakeId};
    use crate::model::nest::tests::add_nest;

    /// A part with one of each id field, each id its own number from 100.
    pub(crate) fn part_with_every_id() -> Part {
        let mut part = Part::new(100);
        (part.output, part.parent, part.nest) = (Some(101), Some(102), Some(NestId(103)));
        part.sends.push(Send { target: 104, level: 0.0, pre: false });
        part.meta.insert("vcas".into(), json!([105]));
        let device: DeviceInst = serde_json::from_value(json!({
            "id": 110, "kind": "gain", "bypass": false, "params": {},
            "sidechain": 111, "outputs": { "1": 112 },
        }))
        .expect("a device");
        part.devices.push(Arc::new(device));
        let mut node = 112;
        let chain = Chain::serial([DeviceId::new(110)], &mut || {
            node += 1;
            NodeId::new(node)
        });
        part.chain = Some(Arc::new(chain));
        let target = Target::Param { device: 110, param: "gain".into() };
        let lane = Lane { id: 120, target, enabled: true, points: Vec::new(), shapes: Vec::new(), states: Vec::new() };
        part.lanes.push(Arc::new(lane));
        let kind = "midi".parse().expect("a kind");
        part.clip_lanes.push(Arc::new(ClipLane::new(LaneId::new(130), TakeId::new(131), kind)));
        let notes = ClipContent::Midi { notes: Default::default(), controls: Vec::new() };
        part.clips.push(Arc::new(Clip { take: Some(TakeId::new(131)), ..Clip::new(140, notes.clone()) }));
        part.cues.push(Arc::new(Clip { take: Some(TakeId::new(131)), ..Clip::new(141, notes) }));
        let nest = ClipContent::Nest { nest: NestId(103), offset: 0.0, play: NestPlay::Part(150) };
        part.clips.push(Arc::new(Clip::new(142, nest)));
        part
    }

    fn numbers(value: &Value, out: &mut Vec<u64>) {
        match value {
            Value::Number(n) => out.extend(n.as_u64()),
            Value::Array(list) => list.iter().for_each(|v| numbers(v, out)),
            Value::Object(map) => map.values().for_each(|v| numbers(v, out)),
            _ => {}
        }
    }

    #[test]
    fn the_walk_sees_every_id_field_of_a_part() {
        let part = part_with_every_id();
        let mut seen = Vec::new();
        part.ids(&mut |field, id| seen.push((field, id)));
        let fields: BTreeSet<u64> = seen.iter().map(|(_, id)| *id).collect();
        let mut written = Vec::new();
        numbers(&serde_json::to_value(&part).expect("json"), &mut written);
        let ids_in_file: BTreeSet<u64> = written.into_iter().filter(|n| *n >= 100).collect();
        assert_eq!(fields, ids_in_file, "each id that the part's file holds is a field of the walk");
        let owns: BTreeSet<(IdKind, u64)> = seen.iter().filter(|(f, _)| f.own).map(|(f, id)| (f.kind, *id)).collect();
        assert_eq!(
            owns,
            BTreeSet::from([
                (IdKind::Part, 100),
                (IdKind::Device, 110),
                (IdKind::Lane, 120),
                (IdKind::ClipLane, 130),
                (IdKind::Take, 131),
                (IdKind::Clip, 140),
                (IdKind::Clip, 141),
                (IdKind::Clip, 142),
            ])
        );
    }

    #[test]
    fn a_shift_moves_each_id_and_each_reference_by_the_same_amount() {
        let mut p = Project::default();
        let mut part = part_with_every_id();
        (part.output, part.parent, part.nest, part.sends) = (None, None, None, vec![Send { target: MASTER_ID, level: 0.0, pre: false }]);
        part.meta.clear();
        Arc::make_mut(&mut part.devices[0]).sidechain = None;
        Arc::make_mut(&mut part.devices[0]).outputs.clear();
        Arc::make_mut(&mut part.clips[1]).content = ClipContent::Nest { nest: NestId(7), offset: 0.0, play: NestPlay::Part(100) };
        p.parts.push(Arc::new(part));
        let mut before = Vec::new();
        p.ids(&mut |field, id| before.push((field, id)));
        p.ids_mut(&mut |field, id| {
            if !(field.kind == IdKind::Part && *id == MASTER_ID) {
                *id += 1000;
            }
        });
        let mut after = Vec::new();
        p.ids(&mut |field, id| after.push((field, id)));
        let moved: Vec<(IdField, u64)> =
            before.iter().map(|&(f, id)| (f, if f.kind == IdKind::Part && id == MASTER_ID { id } else { id + 1000 })).collect();
        assert_eq!(after, moved);
        let owns: BTreeSet<(IdKind, u64)> = after.iter().filter(|(f, _)| f.own).map(|(f, id)| (f.kind, *id)).collect();
        for (field, id) in &after {
            let resolves = match field.kind {
                IdKind::Nest | IdKind::Node => true,
                IdKind::Part if *id == MASTER_ID => true,
                kind => owns.contains(&(kind, *id)),
            };
            assert!(field.own || resolves, "the reference {field:?} {id} still names a thing");
        }
        let mut q = Project::default();
        add_nest(&mut q, 7, "Fill", Vec::new());
        q.ids_mut(&mut |field, id| {
            if field.kind != IdKind::Part || *id != MASTER_ID {
                *id += 1;
            }
        });
        assert_eq!(q.nests.keys().copied().collect::<Vec<_>>(), [NestId(8)], "a nest is kept by its new id");
        assert_eq!(q.nests[&NestId(8)].master, 9);
    }

    #[test]
    fn renewing_takes_moves_the_clips_and_the_playing_take_with_them() {
        let mut part = part_with_every_id();
        let mut next = 500;
        part.renew_ids(|k| matches!(k, IdKind::ClipLane | IdKind::Take), &mut || {
            next += 1;
            next
        });
        let lane = &part.clip_lanes[0];
        assert_eq!((lane.id.get(), lane.takes[0].id.get(), lane.active.get()), (501, 502, 502));
        let takes: Vec<Option<u64>> = part.clips.iter().chain(&part.cues).map(|c| c.take.map(TakeId::get)).collect();
        assert_eq!(takes, [Some(502), None, Some(502)], "the clip, the nest clip and the cue");
        assert_eq!(part.clips[0].id, 140, "the clips keep their ids");
    }
}
