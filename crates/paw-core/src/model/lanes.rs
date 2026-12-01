//! The clip lanes of a part: typed rows of time, each with takes.
//!
//! A lane holds clips of one clip kind. Its clips are in takes, and one
//! take of each lane plays. The part keeps the clips of all its lanes in
//! one list (`Part::clips`), and each clip names its take (`Clip::take`):
//! the runs of that list, the undo history that shares them and the sync
//! that compares them stay as they are, and the engine gets the same clips.
//!
//! [`Project::fit_lanes`] runs after each edit and keeps three rules, for
//! the parts that the edit changed. [`Project::with_lanes_fitted`] checks
//! all three for a whole project.
//!
//! - No lane id or take id is the id of another thing of the project. A
//!   part whose lanes or takes have the id of another part's thing, or of
//!   another thing of the part (a copy, a subproject), gets new ones.
//! - Each clip is on a take of a lane of its kind. A clip with no take, or
//!   with the take of another part, goes on the playing take of the first
//!   lane of its kind, and a part with no lane of that kind gets one.
//! - A plain lane (as the fit makes it) that holds no clip goes.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::arm::Arm;
use super::kinds::{ClipFamily, KindId};
use paw_types::stream::Props;
use super::serde_util::is_default;
use super::{ById, Clip, Id, IdField, IdKind, Lane, LaneId, Part, Project, Stack, TakeId};

/// A lane of a part, of any kind: a clip lane, or a curve or state lane.
/// The part keeps its lanes in one list, in order (`Part::lanes`). The
/// files keep each lane with its `kind`: the clip kind of a clip lane, or
/// `curve` or `state`. A clip lane has `takes`, and a curve or state lane
/// has none ([`PartLane::is_clip_record`]).
#[derive(Clone, Debug)]
pub(crate) enum PartLane {
    Clips(Arc<ClipLane>),
    Curve(Arc<Lane>),
}

impl PartLane {
    pub(crate) fn id(&self) -> Id {
        match self {
            Self::Clips(lane) => lane.id.get(),
            Self::Curve(lane) => lane.id,
        }
    }

    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Clips(lane) => &lane.name,
            Self::Curve(lane) => &lane.name,
        }
    }

    pub(crate) fn as_clips(&self) -> Option<&Arc<ClipLane>> {
        match self {
            Self::Clips(lane) => Some(lane),
            Self::Curve(_) => None,
        }
    }

    pub(crate) fn as_curve(&self) -> Option<&Arc<Lane>> {
        match self {
            Self::Curve(lane) => Some(lane),
            Self::Clips(_) => None,
        }
    }

    /// Whether `self` and `other` are the one shared lane.
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Clips(a), Self::Clips(b)) => Arc::ptr_eq(a, b),
            (Self::Curve(a), Self::Curve(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl From<ClipLane> for PartLane {
    fn from(lane: ClipLane) -> Self {
        Self::Clips(Arc::new(lane))
    }
}

impl From<Lane> for PartLane {
    fn from(lane: Lane) -> Self {
        Self::Curve(Arc::new(lane))
    }
}

impl Serialize for PartLane {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Clips(lane) => lane.serialize(serializer),
            Self::Curve(lane) => lane.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for PartLane {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let value = Value::deserialize(deserializer)?;
        if Self::is_clip_record(&value) {
            serde_json::from_value(value).map(|lane: ClipLane| Self::from(lane)).map_err(D::Error::custom)
        } else {
            serde_json::from_value(value).map(|lane: Lane| Self::from(lane)).map_err(D::Error::custom)
        }
    }
}

impl PartLane {
    /// Whether `record`, a lane as the files keep it, is a clip lane: it
    /// has `takes`.
    pub(crate) fn is_clip_record(record: &Value) -> bool {
        record.get("takes").is_some()
    }
}

/// A row of a part that holds clips of one kind, in takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "ClipLane")]
pub(crate) struct ClipLane {
    pub id: LaneId,
    pub name: String,
    /// The one kind of clip that the lane holds: `midi`, `audio`, `nest`,
    /// or a kind that an extension defines.
    #[schemars(with = "String", extend("x-teal" = "ClipKind"))]
    pub kind: KindId<ClipFamily>,
    /// The versions of the lane's content, in order. Never empty.
    pub takes: Vec<Take>,
    /// The take that plays: one of `takes`.
    pub active: TakeId,
    /// The modifiers of a MIDI lane: each clip of the lane plays the
    /// result of its own stack and then of this one.
    #[serde(default, rename = "modifiers", skip_serializing_if = "Stack::is_empty")]
    pub stack: Stack,
    /// A muted lane plays nothing.
    #[serde(default, skip_serializing_if = "is_default")]
    pub mute: bool,
    /// How the lane records (`model/arm.rs`). It stays at rest on a lane
    /// whose kind does not record.
    #[serde(default, skip_serializing_if = "Arm::is_rest")]
    pub arm: Arm,
    /// The properties of the stream that the lane gives, beside its base
    /// kind: `channels` of audio, `lyrics` of MIDI. A property that it
    /// does not name has the default of its stream.
    #[serde(default, skip_serializing_if = "Props::is_empty")]
    #[schemars(with = "std::collections::BTreeMap<String, serde_json::Value>", extend("x-teal" = "StreamProps"))]
    pub props: Props,
    /// Free-form data for extensions.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
}

/// One version of a lane's content: the clips that name it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "Take")]
pub(crate) struct Take {
    pub id: TakeId,
    pub name: String,
}

/// The name of the first take of a lane.
const FIRST_TAKE: &str = "1";

impl ClipLane {
    /// A lane of `kind` with one take, which plays.
    pub(crate) fn new(id: LaneId, take: TakeId, kind: KindId<ClipFamily>) -> Self {
        Self {
            id,
            name: default_name(kind.as_str()),
            kind,
            takes: vec![Take { id: take, name: FIRST_TAKE.into() }],
            active: take,
            stack: Stack::default(),
            mute: false,
            arm: Arm::default(),
            props: Props::default(),
            meta: Map::new(),
        }
    }

    pub(crate) fn has_take(&self, take: TakeId) -> bool {
        self.takes.iter().any(|t| t.id == take)
    }

    /// Whether the lane is as the fit makes it: its default name, one take
    /// with the first name, no modifiers, not muted, its arm at rest and no
    /// data of extensions. Such a lane goes when it holds no clip.
    fn is_plain(&self) -> bool {
        self.name == default_name(self.kind.as_str())
            && matches!(&self.takes[..], [take] if take.name == FIRST_TAKE)
            && self.stack.is_empty()
            && !self.mute
            && self.arm.is_rest()
            && self.meta.is_empty()
    }
}

/// The name of a new lane of the clip kind `kind`.
fn default_name(kind: &str) -> String {
    match kind {
        "midi" => "Notes".into(),
        "audio" => "Audio".into(),
        "nest" => "Subprojects".into(),
        other => other.into(),
    }
}

impl Part {
    /// The clip lanes of the part, in the order of its lanes.
    pub(crate) fn clip_lanes(&self) -> impl DoubleEndedIterator<Item = &Arc<ClipLane>> + Clone {
        self.lanes.iter().filter_map(PartLane::as_clips)
    }

    /// The curve and state lanes of the part, in the order of its lanes.
    pub(crate) fn curve_lanes(&self) -> impl DoubleEndedIterator<Item = &Arc<Lane>> + Clone {
        self.lanes.iter().filter_map(PartLane::as_curve)
    }

    pub(crate) fn clip_lanes_mut(&mut self) -> impl Iterator<Item = &mut Arc<ClipLane>> {
        self.lanes.iter_mut().filter_map(|lane| match lane {
            PartLane::Clips(lane) => Some(lane),
            PartLane::Curve(_) => None,
        })
    }

    pub(crate) fn curve_lanes_mut(&mut self) -> impl Iterator<Item = &mut Arc<Lane>> {
        self.lanes.iter_mut().filter_map(|lane| match lane {
            PartLane::Curve(lane) => Some(lane),
            PartLane::Clips(_) => None,
        })
    }

    /// The curve or state lane `id` of this part.
    pub(crate) fn curve_lane(&self, id: Id) -> Option<&Arc<Lane>> {
        self.curve_lanes().find(|l| l.id == id)
    }

    pub(crate) fn curve_lane_mut(&mut self, id: Id) -> Option<&mut Lane> {
        self.curve_lanes_mut().find(|l| l.id == id).map(Arc::make_mut)
    }

    /// Put what `f` makes of each curve and state lane in its place.
    pub(crate) fn map_curve_lanes(&mut self, mut f: impl FnMut(&Lane) -> Lane) {
        for lane in self.curve_lanes_mut() {
            *lane = Arc::new(f(lane));
        }
    }

    /// Put a new clip lane after the last clip lane of the part, or first
    /// when it has none: the lanes of clips keep their place above the
    /// curve and state lanes when one is made again. A name that another
    /// lane of the part has gets a number (`Notes 2`).
    pub(crate) fn add_clip_lane(&mut self, mut lane: ClipLane) {
        lane.name = self.free_lane_name(&lane.name, None);
        let at = self.lanes.iter().rposition(|lane| lane.as_clips().is_some()).map_or(0, |last| last + 1);
        self.lanes.insert(at, lane.into());
    }

    /// Remove each curve and state lane, and keep the clip lanes.
    pub(crate) fn clear_curve_lanes(&mut self) {
        self.lanes.retain(|lane| lane.as_clips().is_some());
    }

    /// Whether the clip lanes of the part are the ones of `before`, the
    /// same part in an earlier state: shared, in the same order.
    pub(crate) fn same_clip_lanes(&self, before: &Part) -> bool {
        self.clip_lanes().count() == before.clip_lanes().count() && self.clip_lanes().zip(before.clip_lanes()).all(|(a, b)| Arc::ptr_eq(a, b))
    }

    /// Whether the curve and state lanes of the part are the ones of
    /// `before`: shared, in the same order.
    pub(crate) fn same_curve_lanes(&self, before: &Part) -> bool {
        self.curve_lanes().count() == before.curve_lanes().count() && self.curve_lanes().zip(before.curve_lanes()).all(|(a, b)| Arc::ptr_eq(a, b))
    }

    /// Whether the lanes of the part are the ones of `before`: shared, in
    /// the same order.
    pub(crate) fn same_lanes(&self, before: &Part) -> bool {
        self.lanes.len() == before.lanes.len() && self.lanes.iter().zip(&before.lanes).all(|(a, b)| a.is(b))
    }

    /// The lane that holds take `take`.
    pub(crate) fn lane_of_take(&self, take: TakeId) -> Option<&ClipLane> {
        self.clip_lanes().map(|l| &**l).find(|l| l.has_take(take))
    }

    /// The stack of the lane that holds `clip`, which runs after the stack
    /// of the clip. Empty for a clip on no lane.
    pub(crate) fn lane_stack(&self, clip: &Clip) -> &Stack {
        static EMPTY: Stack = Stack(Vec::new());
        clip.take.and_then(|take| self.lane_of_take(take)).map_or(&EMPTY, |lane| &lane.stack)
    }

    /// Whether the stacks of the clip lanes are those of `before`, the
    /// same part in an earlier state.
    pub(crate) fn same_lane_stacks(&self, before: &Part) -> bool {
        fn stacks(part: &Part) -> impl Iterator<Item = (LaneId, &Stack)> {
            part.clip_lanes().map(|lane| (lane.id, &lane.stack))
        }
        self.same_clip_lanes(before) || stacks(self).eq(stacks(before))
    }

    /// Whether `clip` plays: it is on the playing take of a lane that is
    /// not muted, or on no lane of this part.
    pub(crate) fn plays(&self, clip: &Clip) -> bool {
        let Some(take) = clip.take else { return true };
        self.lane_of_take(take).is_none_or(|lane| lane.active == take && !lane.mute)
    }

    /// The playing take of each lane that is not muted, in the order of
    /// the lanes.
    pub(crate) fn playing_takes(&self) -> impl Iterator<Item = TakeId> + '_ {
        self.clip_lanes().filter(|lane| !lane.mute).map(|lane| lane.active)
    }

    /// The lane `id` of this part.
    pub(crate) fn clip_lane(&self, id: LaneId) -> Option<&ClipLane> {
        self.clip_lanes().map(|l| &**l).find(|l| l.id == id)
    }

    /// Whether `clip` is on a take of a lane of its kind.
    fn on_its_lane(&self, clip: &Clip) -> bool {
        clip.take
            .and_then(|take| self.lane_of_take(take))
            .is_some_and(|lane| lane.kind == clip.content.kind_id())
    }

    /// Put each clip at `places` that is not on a lane of its kind on the
    /// playing take of the first lane of its kind, and make that lane when
    /// the part has none. New lanes and takes take their ids from
    /// `next_id`. True when a clip moved.
    fn fit_lanes(&mut self, places: Range<usize>, next_id: &mut Id) -> bool {
        let lost: Vec<usize> = places.filter(|&i| !self.on_its_lane(&self.clips[i])).collect();
        for &i in &lost {
            let kind = self.clips[i].content.kind_id();
            let found = self.clip_lanes().find(|l| l.kind == kind).map(|lane| lane.active);
            let take = match found {
                Some(take) => take,
                None => {
                    let lane = ClipLane::new(LaneId::new(fresh(next_id)), TakeId::new(fresh(next_id)), kind);
                    let take = lane.active;
                    self.add_clip_lane(lane);
                    take
                }
            };
            Arc::make_mut(&mut self.clips[i]).take = Some(take);
        }
        !lost.is_empty()
    }

    /// Whether a plain lane holds no clip.
    fn has_empty_lane(&self) -> bool {
        let used = self.used_takes();
        self.clip_lanes().any(|l| self.is_unused(l, &used))
    }

    /// Remove each plain lane that no clip is on. True when one went.
    fn drop_empty_lanes(&mut self) -> bool {
        let used = self.used_takes();
        let before = self.lanes.len();
        let unused: HashSet<LaneId> = self.clip_lanes().filter(|l| self.is_unused(l, &used)).map(|l| l.id).collect();
        self.lanes.retain(|l| l.as_clips().is_none_or(|l| !unused.contains(&l.id)));
        self.lanes.len() != before
    }

    /// Whether `lane` is a plain lane that no clip is on and that no
    /// producer reads or feeds.
    fn is_unused(&self, lane: &ClipLane, used: &HashSet<TakeId>) -> bool {
        lane.is_plain() && !used.contains(&lane.active) && !self.producers_name(lane.id) && self.lane_strip(lane.id).is_none()
    }

    /// Whether a producer of the part graph reads lane `lane` or keeps its
    /// result in it.
    fn producers_name(&self, lane: LaneId) -> bool {
        self.graph.producers().any(|(_, p)| p.reads.iter().chain(&p.store).any(|end| end.lane == lane))
    }

    pub(super) fn used_takes(&self) -> HashSet<TakeId> {
        self.clips.iter().filter_map(|c| c.take).collect()
    }

    /// Give each lane and take of the part a new id from `next_id`, and
    /// move its clips and cues to the new takes: what a copy of a part
    /// needs, so that two parts never share a lane or a take.
    pub(crate) fn renew_lanes(&mut self, next_id: &mut impl FnMut() -> Id) {
        self.renew_ids(is_lane_kind, next_id);
    }

    /// The ids of the part's lanes and takes.
    fn lane_ids(&self) -> Vec<Id> {
        let mut out = Vec::new();
        self.ids(&mut |field, id| {
            if field.own && is_lane_kind(field.kind) {
                out.push(id);
            }
        });
        out
    }

    /// Refuse a part with a lane that has no take or plays a take that it
    /// does not have, or with a clip on a take of a lane of another kind,
    /// or on a take that no lane of the part has.
    pub(crate) fn check_lanes(&self) -> anyhow::Result<()> {
        for lane in self.clip_lanes() {
            if lane.takes.is_empty() {
                anyhow::bail!("lane {} of {} has no take", lane.name, self.name);
            }
            if !lane.has_take(lane.active) {
                anyhow::bail!("lane {} of {} plays take {}, which it does not have", lane.name, self.name, lane.active);
            }
        }
        for clip in self.clips.iter() {
            let Some(take) = clip.take else { continue };
            let Some(lane) = self.lane_of_take(take) else {
                anyhow::bail!("clip {} is on take {take}, which no lane of {} has", clip.name, self.name);
            };
            if lane.kind != clip.content.kind_id() {
                anyhow::bail!(
                    "clip {} is {}, but lane {} holds {} clips",
                    clip.name,
                    clip.content.kind(),
                    lane.name,
                    lane.kind.as_str()
                );
            }
        }
        Ok(())
    }
}

fn is_lane_kind(kind: IdKind) -> bool {
    matches!(kind, IdKind::ClipLane | IdKind::Take)
}

fn fresh(next_id: &mut Id) -> Id {
    let id = *next_id;
    *next_id += 1;
    id
}

/// What changed in one part since the last fit.
struct Change {
    /// The places of the clips to look at.
    places: Range<usize>,
    /// The lanes changed, or the part is new: its ids may meet those of
    /// another part.
    lanes: bool,
    /// A lane may have lost its last clip.
    emptied: bool,
}

impl Change {
    fn of(part: &Part, old: Option<&Arc<Part>>) -> Self {
        let Some(old) = old else {
            return Self { places: 0..part.clips.len(), lanes: true, emptied: true };
        };
        let lanes = !part.same_clip_lanes(old);
        if lanes {
            return Self { places: 0..part.clips.len(), lanes, emptied: true };
        }
        let (gone, places) = part.clips.changed(&old.clips);
        let kept: HashSet<TakeId> = part.clips.range(places.clone()).filter_map(|c| c.take).collect();
        let emptied = old.clips.range(gone).filter_map(|c| c.take).any(|t| !kept.contains(&t));
        Self { places, lanes, emptied }
    }
}

impl Project {
    /// Keep the rules of the module, looking only at what changed since
    /// `before` (the parts and the master that the last fit saw), or at
    /// every part when `before` is `None`. True when a part changed.
    pub(crate) fn fit_lanes(&mut self, before: Option<(&[Arc<Part>], &Arc<Part>)>, next_id: &mut Id) -> bool {
        let mut moved = false;
        let mut old_parts = ById::new(before.map_or(&[][..], |(parts, _)| parts), |p: &Arc<Part>| p.id);
        let mut changes = Vec::new();
        for (index, part) in self.parts.iter().chain(std::iter::once(&self.master)).enumerate() {
            let old = match before {
                Some((_, master)) if part.id == master.id => Some(master),
                Some(_) => old_parts.find(part.id),
                None => None,
            };
            if old.is_some_and(|o| Arc::ptr_eq(o, part)) {
                continue;
            }
            changes.push((index, Change::of(part, old)));
        }
        if changes.iter().any(|(_, c)| c.lanes) {
            moved |= self.renew_shared_lanes(&changes, next_id);
        }
        for (index, change) in changes {
            let part = if index == self.parts.len() { &mut self.master } else { &mut self.parts[index] };
            if !part.clips.range(change.places.clone()).all(|c| part.on_its_lane(c)) {
                moved |= Arc::make_mut(part).fit_lanes(change.places, next_id);
            }
            if change.emptied && part.has_empty_lane() {
                moved |= Arc::make_mut(part).drop_empty_lanes();
            }
            if change.lanes && !part.graph.lane_feeds.is_empty() {
                moved |= Arc::make_mut(part).drop_lost_lane_strips();
            }
        }
        moved
    }

    /// Give new lane and take ids to each part of `changes` whose lanes
    /// changed and that has a lane or take id that another thing of the
    /// project has: a thing of another part, another thing of the part, a
    /// nest or a rack definition. Of two changed parts with one lane id,
    /// the later one gets new ids. It collects only the lane and take ids
    /// of the changed parts, and reads the other ids without keeping them.
    /// The converter of old parts (`OldArm::put`) gives a lane that it
    /// makes the id of its part as the lane and take id, which this renews.
    fn renew_shared_lanes(&mut self, changes: &[(usize, Change)], next_id: &mut Id) -> bool {
        let count = self.parts.len();
        let changed: Vec<usize> = changes.iter().filter(|(_, c)| c.lanes).map(|(i, _)| *i).collect();
        let lanes: Vec<Vec<Id>> =
            changed.iter().map(|&i| if i == count { &self.master } else { &self.parts[i] }.lane_ids()).collect();
        let wanted: HashSet<Id> = lanes.iter().flatten().copied().collect();
        let mut clash: HashSet<Id> = HashSet::new();
        let mut mark = |field: IdField, id: Id, lanes_too: bool| {
            if field.own && (lanes_too || !is_lane_kind(field.kind)) && wanted.contains(&id) {
                clash.insert(id);
            }
        };
        for (i, part) in self.all_parts().enumerate() {
            let lanes_too = !changed.contains(&i);
            part.ids(&mut |field, id| mark(field, id, lanes_too));
        }
        self.outer_ids(&mut |field, id| mark(field, id, true));
        let mut taken: HashSet<Id> = HashSet::new();
        let mut renewed = false;
        for (&index, ids) in changed.iter().zip(lanes) {
            let mut once = HashSet::new();
            let shares = ids.iter().any(|id| clash.contains(id) || taken.contains(id) || !once.insert(*id));
            let part = if index == count { &mut self.master } else { &mut self.parts[index] };
            if shares {
                Arc::make_mut(part).renew_lanes(&mut || fresh(next_id));
                renewed = true;
                taken.extend(part.lane_ids());
            } else {
                taken.extend(ids);
            }
        }
        renewed
    }

    /// A copy of the project with the rules of the module kept, made only
    /// when one is not: what a project file writes. New lanes take ids
    /// after the largest id in use.
    pub(crate) fn with_lanes_fitted(&self) -> std::borrow::Cow<'_, Project> {
        let (mut seen, mut twice, mut lanes) = (HashSet::new(), HashSet::new(), Vec::new());
        self.ids(&mut |field, id| {
            if field.own {
                if !seen.insert(id) {
                    twice.insert(id);
                }
                if is_lane_kind(field.kind) {
                    lanes.push(id);
                }
            }
        });
        let shared = lanes.iter().any(|id| twice.contains(id));
        let fits = !shared && self.all_parts().all(|p| p.clips.iter().all(|c| p.on_its_lane(c)) && !p.has_empty_lane());
        if fits {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut fitted = self.clone();
        let mut next_id = self.max_id() + 1;
        fitted.fit_lanes(None, &mut next_id);
        std::borrow::Cow::Owned(fitted)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn clip(id: Id, content: Value) -> Arc<Clip> {
        Arc::new(serde_json::from_value(json!({
            "id": id, "name": format!("c{id}"), "start": 0.0, "length": 4.0, "muted": false,
            "content": content,
        })).unwrap())
    }

    fn midi(id: Id) -> Arc<Clip> {
        clip(id, json!({ "kind": "midi", "notes": [] }))
    }

    fn audio(id: Id) -> Arc<Clip> {
        clip(id, json!({ "kind": "audio", "file": "a.wav", "offset": 0.0, "gain": 0.0 }))
    }

    fn project_with(clips: Vec<Arc<Clip>>) -> Project {
        let mut p = Project::default();
        let mut part = Part::new(1);
        part.name = "Bass".into();
        part.clips = clips.into();
        p.parts.push(Arc::new(part));
        p
    }

    fn takes(part: &Part) -> Vec<Option<u64>> {
        part.clips.iter().map(|c| c.take.map(TakeId::get)).collect()
    }

    #[test]
    fn each_clip_kind_gets_a_lane_with_one_playing_take() {
        let mut p = project_with(vec![midi(2), audio(3), midi(4)]);
        let mut next_id = 10;
        assert!(p.fit_lanes(None, &mut next_id));
        let part = &p.parts[0];
        let kinds: Vec<&str> = part.clip_lanes().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, ["midi", "audio"], "one lane for each kind, in the order of the clips");
        let notes = part.clip_lanes().next().expect("a lane");
        assert_eq!((notes.id.get(), notes.active.get(), notes.name.as_str()), (10, 11, "Notes"));
        assert_eq!(takes(part), [Some(11), Some(13), Some(11)]);
        assert_eq!(next_id, 14);
        assert!(!p.fit_lanes(None, &mut next_id), "a fitted project stays as it is");
    }

    #[test]
    fn a_clip_with_the_take_of_another_part_goes_on_a_lane_of_this_part() {
        let mut p = project_with(vec![midi(2)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        let before = p.clone();
        let mut moved = (*midi(3)).clone();
        moved.take = Some(TakeId::new(99));
        Arc::make_mut(&mut p.parts[0]).clips.push(Arc::new(moved));
        assert!(p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id));
        assert_eq!(takes(&p.parts[0]), [Some(11), Some(11)]);
        assert_eq!(p.parts[0].clip_lanes().count(), 1, "no new lane: the part has one of its kind");
    }

    #[test]
    fn a_copy_of_a_part_gets_lanes_and_takes_of_its_own() {
        let mut p = project_with(vec![midi(2)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        let before = p.clone();
        let mut copy = (*p.parts[0]).clone();
        copy.id = 20;
        copy.clips = vec![Arc::new(Clip { id: 21, ..(*p.parts[0].clips[0]).clone() })].into();
        p.parts.push(Arc::new(copy));
        p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id);
        let lane = p.parts[1].clip_lanes().next().expect("a lane");
        assert_eq!((lane.id.get(), lane.active.get()), (12, 13), "new ids after the first part's");
        assert_eq!(takes(&p.parts[1]), [Some(13)], "its clip on its own take");
        assert_eq!(takes(&p.parts[0]), [Some(11)], "the first part keeps its ids");
        p.validate().unwrap();
    }

    #[test]
    fn a_lane_goes_with_its_last_clip_unless_it_is_more_than_the_fit_made() {
        let mut p = project_with(vec![midi(2), audio(3)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        let before = p.clone();
        let part = Arc::make_mut(&mut p.parts[0]);
        part.clips = vec![midi(2)].into();
        Arc::make_mut(part.clip_lanes_mut().next().expect("a lane")).name = "Lead".into();
        assert!(p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id));
        let names: Vec<&str> = p.parts[0].clip_lanes().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Lead"], "the empty Audio lane goes");
        let before = p.clone();
        Arc::make_mut(&mut p.parts[0]).clips = Vec::<Arc<Clip>>::new().into();
        p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id);
        assert_eq!(p.parts[0].clip_lanes().count(), 1, "a lane with a name of its own stays");
    }

    #[test]
    fn a_clip_of_another_kind_on_a_lane_is_refused() {
        let mut p = project_with(vec![midi(2), audio(3)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        assert!(p.validate().is_ok());
        let part = Arc::make_mut(&mut p.parts[0]);
        Arc::make_mut(&mut part.clips[1]).take = Some(TakeId::new(11));
        let err = p.validate().unwrap_err().to_string();
        assert_eq!(err, "clip c3 is audio, but lane Notes holds midi clips");
        let part = Arc::make_mut(&mut p.parts[0]);
        Arc::make_mut(&mut part.clips[1]).take = Some(TakeId::new(50));
        let err = p.validate().unwrap_err().to_string();
        assert_eq!(err, "clip c3 is on take 50, which no lane of Bass has");
    }

    #[test]
    fn a_lane_with_no_take_or_a_playing_take_it_does_not_have_is_refused() {
        let mut p = project_with(vec![midi(2)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        let lane = Arc::make_mut(Arc::make_mut(&mut p.parts[0]).clip_lanes_mut().next().expect("a lane"));
        lane.active = TakeId::new(7);
        assert_eq!(p.validate().unwrap_err().to_string(), "lane Notes of Bass plays take 7, which it does not have");
        let lane = Arc::make_mut(Arc::make_mut(&mut p.parts[0]).clip_lanes_mut().next().expect("a lane"));
        lane.takes.clear();
        assert_eq!(p.validate().unwrap_err().to_string(), "lane Notes of Bass has no take");
    }

    #[test]
    fn two_parts_with_one_lane_id_are_refused() {
        let mut p = project_with(vec![midi(2)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        let mut copy = (*p.parts[0]).clone();
        copy.id = 20;
        copy.clips = vec![Arc::new(Clip { id: 21, ..(*p.parts[0].clips[0]).clone() })].into();
        p.parts.push(Arc::new(copy));
        assert_eq!(p.validate().unwrap_err().to_string(), "id 10 is used twice");
        assert!(matches!(p.with_lanes_fitted(), std::borrow::Cow::Owned(_)), "a save fits it");
        let fitted = p.with_lanes_fitted().into_owned();
        let lanes: Vec<u64> = fitted.parts.iter().map(|t| t.clip_lanes().next().expect("a lane").id.get()).collect();
        assert_eq!(lanes, [10, 22], "the first part keeps its lane, the later one gets new ids");
        fitted.validate().unwrap();
    }

    #[test]
    fn a_lane_with_the_id_of_another_thing_of_its_part_or_of_a_nest_gets_new_ids() {
        for clash in ["a clip of the part", "its own take", "a nest"] {
            let mut p = project_with(vec![midi(2)]);
            p.fit_lanes(None, &mut 10);
            if clash == "a nest" {
                crate::model::nest::tests::add_nest(&mut p, 50, "Fill", Vec::new());
            }
            let id = match clash {
                "a clip of the part" => 2,
                "its own take" => 11,
                _ => 50,
            };
            Arc::make_mut(Arc::make_mut(&mut p.parts[0]).clip_lanes_mut().next().expect("a lane")).id = LaneId::new(id);
            assert_eq!(p.validate().unwrap_err().to_string(), format!("id {id} is used twice"), "{clash}");
            assert!(matches!(p.with_lanes_fitted(), std::borrow::Cow::Owned(_)), "{clash}: a save fits it");
            let mut next_id = 100;
            assert!(p.fit_lanes(None, &mut next_id), "{clash}: the fit gives new ids");
            let lane = p.parts[0].clip_lanes().next().expect("a lane");
            assert_eq!((lane.id.get(), lane.active.get()), (100, 101), "{clash}");
            assert_eq!(takes(&p.parts[0]), [Some(101)], "{clash}: the clip follows its take");
            p.validate().unwrap();
            assert!(matches!(p.with_lanes_fitted(), std::borrow::Cow::Borrowed(_)), "{clash}: then a save copies nothing");
        }
    }

    #[test]
    fn a_project_file_gives_new_lanes_ids_after_the_largest_in_use() {
        let p = project_with(vec![midi(2)]);
        let fitted = p.with_lanes_fitted().into_owned();
        assert_eq!(fitted.parts[0].clip_lanes().next().expect("a lane").id.get(), 3);
        assert_eq!(takes(&fitted.parts[0]), [Some(4)]);
        let again = serde_json::to_value(&*fitted.with_lanes_fitted()).unwrap();
        assert_eq!(again, serde_json::to_value(&fitted).unwrap(), "a fitted project stays as it is");
    }

    #[test]
    fn a_part_keeps_its_lanes_of_every_kind_in_one_list_that_its_record_keeps_in_order() {
        let mut p = project_with(vec![midi(2)]);
        Arc::make_mut(&mut p.parts[0]).add_lane(Lane::new(20, crate::model::LaneBase::Curve), &crate::model::Target::Volume);
        let mut next_id = 30;
        p.fit_lanes(None, &mut next_id);
        let part = &p.parts[0];
        let record = serde_json::to_value(&**part).unwrap();
        let kinds: Vec<(&str, &str)> = record["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|lane| (lane["name"].as_str().unwrap(), lane["kind"].as_str().unwrap()))
            .collect();
        assert_eq!(kinds, [("Notes", "midi"), ("Volume", "curve")], "a new lane of clips goes above the curve lanes");
        assert!(record.get("clip_lanes").is_none(), "no second list");
        let back: Part = serde_json::from_value(record.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), record, "the record reads back the same");
        let (clips, curves) = (back.clip_lanes().count(), back.curve_lanes().count());
        assert_eq!((clips, curves), (1, 1), "a lane of each kind");
    }

    #[test]
    fn a_part_record_with_clip_lanes_of_an_older_paw_is_refused() {
        let p = project_with(Vec::new());
        let mut record = serde_json::to_value(&*p.parts[0]).unwrap();
        record["clip_lanes"] = json!([]);
        let err = serde_json::from_value::<Part>(record).expect_err("refused");
        assert_eq!(
            err.to_string(),
            "part 1 (Bass) has `clip_lanes`, the list of lanes of an older paw, which this paw does not read: it reads one list, `lanes`"
        );
    }

    #[test]
    fn a_new_lane_of_clips_takes_a_name_that_no_curve_lane_has() {
        let mut p = project_with(vec![midi(2)]);
        let mut notes = Lane::new(20, crate::model::LaneBase::Curve);
        notes.name = "Notes".into();
        Arc::make_mut(&mut p.parts[0]).add_lane(notes, &crate::model::Target::Volume);
        let mut next_id = 30;
        p.fit_lanes(None, &mut next_id);
        let names: Vec<&str> = p.parts[0].lanes.iter().map(PartLane::name).collect();
        assert_eq!(names, ["Notes 2", "Notes"]);
    }
}
