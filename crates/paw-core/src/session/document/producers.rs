//! The edits of the producer nodes of a part graph and of their lanes: the
//! apply of the producers of a text (`paw.api.part_graph_apply`), and the
//! detach of a derived lane (ADR 0025).

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use paw_types::kinds::{ClipFamily, KindId};

use super::Document;
use crate::model::graph::{LaneName, ProducerRecord, made_word, producer_place, Made};
use crate::model::{ClipLane, Id, LaneId, Part, TakeId};

/// What `paw.api.lane_detach` cut.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "LaneDetached")]
pub(crate) struct Detached {
    /// The producer whose store wire went, as `#p1 drop2`: the lane is no
    /// longer a derived lane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub producer: Option<String>,
    /// How many takes of the clips of the lane lost their provenance: a
    /// derived take became a source take, and a rendered take lost the
    /// record of what it was rendered from.
    pub takes: usize,
}

/// The words of producer `record` in a change: `#p1 drop2`.
fn named(record: &ProducerRecord) -> String {
    format!("#{} {}", made_word(Made::Producer(record.place)), record.kind)
}

impl Document {
    /// The clip kind of a new lane that the producer `kind` feeds: the clip
    /// kind of the stream of its main output, `midi` when the producer is
    /// not defined.
    fn lane_kind_for(&self, record: &ProducerRecord) -> Result<KindId<ClipFamily>> {
        let stream = self.kinds.producer(&record.kind).map_or("midi", |spec| spec.output_stream());
        let kind: KindId<ClipFamily> = stream.parse().with_context(|| format!("the stream `{stream}`"))?;
        let gives = matches!(stream, "midi" | "audio") || self.kinds.gives(&kind) == Some(stream);
        if !gives {
            bail!("{}: no clip kind holds the stream `{stream}` of its output, so paw makes no lane for it", named(record));
        }
        Ok(kind)
    }

    /// What an apply of `records` in place of the producers of part `part`
    /// changes, in words: nothing when they are the same.
    ///
    /// # Errors
    ///
    /// A producer that reads a lane that the part does not have, or that
    /// needs a new lane of a stream that no clip kind holds.
    pub(crate) fn producers_plan(&self, part: Id, records: &[ProducerRecord]) -> Result<Vec<String>> {
        let t = self.project.part(part).with_context(|| format!("no part {part}"))?;
        let now = t.producer_records();
        if now == records {
            return Ok(Vec::new());
        }
        let has = |name: &LaneName| t.clip_lanes().any(|lane| lane.name == name.lane);
        let mut changes = Vec::new();
        for record in records {
            if let Some(missing) = record.reads.iter().find(|name| !has(name)) {
                bail!("{} reads \"{}\", which is not a lane of {}: a producer reads a lane of its part", named(record), missing.lane, t.name);
            }
            let was = now.iter().find(|r| r.place == record.place);
            match was {
                None => changes.push(format!("producer {}", named(record))),
                Some(was) if was != record => changes.push(format!("producer {} changed", named(record))),
                Some(_) => {}
            }
            stores_in_clips(t, record)?;
            if let Some(store) = &record.store
                && was.and_then(|w| w.store.as_ref()) != Some(store)
            {
                if has(store) {
                    changes.push(format!("{} keeps its result in the lane {}", named(record), store.lane));
                } else {
                    self.lane_kind_for(record)?;
                    changes.push(format!("new lane {}, which {} feeds", store.lane, named(record)));
                }
            }
        }
        changes.extend(now.iter().filter(|was| !records.iter().any(|r| r.place == was.place)).map(|was| format!("no producer {}", named(was))));
        Ok(changes)
    }

    /// Put `records` in place of the producers of part `part`, as one
    /// edit. A store wire into a lane that the part does not have makes the
    /// lane, of the clip kind of the stream of the producer.
    ///
    /// # Errors
    ///
    /// The errors of [`Document::producers_plan`].
    pub(crate) fn producers_apply(&mut self, part: Id, records: Vec<ProducerRecord>) -> Result<()> {
        let t = self.project.part(part).with_context(|| format!("no part {part}"))?;
        let mut new_lanes: Vec<(String, KindId<ClipFamily>)> = Vec::new();
        for record in &records {
            stores_in_clips(t, record)?;
            if let Some(store) = &record.store
                && !t.clip_lanes().any(|lane| lane.name == store.lane)
                && !new_lanes.iter().any(|(name, _)| *name == store.lane)
            {
                new_lanes.push((store.lane.clone(), self.lane_kind_for(record)?));
            }
        }
        let lanes: Vec<ClipLane> = new_lanes
            .into_iter()
            .map(|(name, kind)| {
                let mut lane = ClipLane::new(LaneId::new(self.new_id()), TakeId::new(self.new_id()), kind);
                lane.name = name;
                lane
            })
            .collect();
        self.edit(|p| {
            let t = p.part_in(part)?;
            for lane in lanes {
                t.add_clip_lane(lane);
            }
            let missing = t.set_producers(records);
            if let Some(name) = missing.first() {
                bail!("no lane \"{name}\" in {}", t.name);
            }
            Ok(())
        })
    }

    /// Cut the provenance of clip lane `lane`: the store wire that feeds it
    /// goes, and each take of its clips that a producer made or that a
    /// render made from a derived take becomes a source take with no
    /// provenance. No producer runs for it again. One edit.
    ///
    /// # Errors
    ///
    /// No lane `lane`, or a lane that no producer feeds and whose clips have
    /// no take with a provenance: it has no provenance to cut.
    pub(crate) fn lane_detach(&mut self, lane: Id) -> Result<Detached> {
        let lane_id = LaneId::new(lane);
        let (part, found) = self.project.find_clip_lane(lane_id).with_context(|| format!("no lane {lane}"))?;
        let name = found.name.clone();
        let t = self.project.part(part).context("the part went")?;
        let producer = t.graph.store_of(lane_id).and_then(|(id, p)| Some(format!("#{} {}", made_word(Made::Producer(producer_place(id)?)), p.kind)));
        let takes = derived_takes(t, lane_id);
        if producer.is_none() && takes == 0 {
            bail!("the lane {name} has no provenance: no producer feeds it, and no take of its clips was derived or rendered");
        }
        self.edit(|p| {
            let t = p.part_in(part)?;
            let graph = Arc::make_mut(&mut t.graph);
            for node in graph.nodes.values_mut() {
                if let crate::model::graph::Body::Producer(producer) = &mut node.body
                    && producer.store.as_ref().is_some_and(|end| end.lane == lane_id)
                {
                    producer.store = None;
                }
            }
            let on_lane = lane_takes(t, lane_id);
            for clip in t.clips.iter_mut().filter(|c| c.take.is_some_and(|take| on_lane.contains(&take))) {
                let clip = Arc::make_mut(clip);
                if let Some(takes) = clip.takes.as_mut() {
                    for take in &mut Arc::make_mut(takes).list {
                        take.provenance = None;
                        take.rendered = None;
                    }
                }
            }
            Ok(())
        })?;
        Ok(Detached { producer, takes })
    }
}

/// The takes of lane `lane` of part `t`.
fn lane_takes(t: &Part, lane: LaneId) -> Vec<TakeId> {
    t.clip_lane(lane).map(|l| l.takes.iter().map(|take| take.id).collect()).unwrap_or_default()
}

/// How many takes of the clips of lane `lane` of part `t` have a
/// provenance: derived takes and rendered takes.
fn derived_takes(t: &Part, lane: LaneId) -> usize {
    let on_lane = lane_takes(t, lane);
    t.clips
        .iter()
        .filter(|c| c.take.is_some_and(|take| on_lane.contains(&take)))
        .filter_map(|c| c.takes.as_deref())
        .map(|takes| takes.list.iter().filter(|take| take.provenance.is_some() || take.rendered.is_some()).count())
        .sum()
}

/// Refuse a store wire of `record` into a curve or state lane of `part`:
/// a producer keeps its result in a lane of clips.
fn stores_in_clips(part: &Part, record: &ProducerRecord) -> Result<()> {
    if let Some(store) = &record.store
        && part.curve_lanes().any(|lane| lane.name == store.lane)
    {
        bail!("{} keeps its result in \"{}\", a curve or state lane of {}: a producer keeps its result in a lane of clips", named(record), store.lane, part.name);
    }
    Ok(())
}
