//! The clip lanes of a part: typed rows of time, each with takes.
//!
//! A lane holds clips of one clip kind. Its clips are in takes, and one
//! take of each lane plays. The part keeps the clips of all its lanes in
//! one list (`Part::clips`), and each clip names its take (`Clip::take`):
//! the runs of that list, the undo history that shares them and the sync
//! that compares them stay as they are, and the engine gets the same clips.
//!
//! [`Project::fit_lanes`] keeps the rule that each clip of a part is on a
//! take of a lane of its kind. A clip with no take, or with the take of
//! another part, goes on the playing take of the first lane of its kind,
//! and a part with no lane of that kind gets one. A lane that holds no
//! clip, and has only its first take and no data of its own, goes.

use std::ops::Range;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::kinds::{ClipFamily, KindId};
use super::{ById, Clip, Id, MASTER_ID, Part, Project, Stack};

/// A row of a part that holds clips of one kind, in takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "ClipLane")]
pub(crate) struct ClipLane {
    pub id: Id,
    pub name: String,
    /// The one kind of clip that the lane holds: `midi`, `audio`, `nest`,
    /// or a kind that an extension defines.
    #[schemars(with = "String", extend("x-teal" = "ClipKind"))]
    pub kind: KindId<ClipFamily>,
    /// The versions of the lane's content, in order. Never empty.
    pub takes: Vec<Take>,
    /// The take that plays: one of `takes`.
    pub active: Id,
    /// The modifiers of the lane, after the stack of each clip. Kept, not
    /// played yet.
    #[serde(default, rename = "modifiers", skip_serializing_if = "Stack::is_empty")]
    pub stack: Stack,
    /// Free-form data for extensions.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
}

/// One version of a lane's content: the clips that name it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "Take")]
pub(crate) struct Take {
    pub id: Id,
    pub name: String,
}

impl ClipLane {
    /// A lane of `kind` with one take, which plays.
    pub(crate) fn new(id: Id, take: Id, kind: KindId<ClipFamily>) -> Self {
        Self {
            id,
            name: default_name(kind.as_str()),
            kind,
            takes: vec![Take { id: take, name: "1".into() }],
            active: take,
            stack: Stack::default(),
            meta: Map::new(),
        }
    }

    pub(crate) fn has_take(&self, take: Id) -> bool {
        self.takes.iter().any(|t| t.id == take)
    }

    /// Whether the lane is as the fit makes it: one take, no modifiers and
    /// no data of extensions.
    fn is_plain(&self) -> bool {
        self.takes.len() == 1 && self.stack.is_empty() && self.meta.is_empty()
    }

    /// The ids of the lane and of its takes.
    pub(crate) fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        std::iter::once(self.id).chain(self.takes.iter().map(|t| t.id))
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
    /// The lane that holds take `take`.
    pub(crate) fn lane_of_take(&self, take: Id) -> Option<&ClipLane> {
        self.clip_lanes.iter().map(|l| &**l).find(|l| l.has_take(take))
    }

    /// The lane `id` of this part.
    pub(crate) fn clip_lane(&self, id: Id) -> Option<&ClipLane> {
        self.clip_lanes.iter().map(|l| &**l).find(|l| l.id == id)
    }

    /// Whether `clip` is on a take of a lane of its kind.
    fn on_its_lane(&self, clip: &Clip) -> bool {
        clip.take
            .and_then(|take| self.lane_of_take(take))
            .is_some_and(|lane| lane.kind.as_str() == clip.content.kind())
    }

    /// Put each clip at `places` that is not on a lane of its kind on the
    /// playing take of the first lane of its kind, and make that lane when
    /// the part has none. New lanes and takes take their ids from
    /// `next_id`. True when a clip moved.
    fn fit_lanes(&mut self, places: Range<usize>, next_id: &mut Id) -> bool {
        let lost: Vec<usize> = places.filter(|&i| !self.on_its_lane(&self.clips[i])).collect();
        for &i in &lost {
            let kind = self.clips[i].content.kind().to_string();
            let take = match self.clip_lanes.iter().find(|l| l.kind.as_str() == kind) {
                Some(lane) => lane.active,
                None => {
                    let Ok(kind) = kind.parse() else { continue };
                    let lane = ClipLane::new(fresh(next_id), fresh(next_id), kind);
                    let take = lane.active;
                    self.clip_lanes.push(Arc::new(lane));
                    take
                }
            };
            Arc::make_mut(&mut self.clips[i]).take = Some(take);
        }
        !lost.is_empty()
    }

    /// Remove each plain lane that no clip is on. True when one went.
    fn drop_empty_lanes(&mut self) -> bool {
        let used: std::collections::HashSet<Id> = self.clips.iter().filter_map(|c| c.take).collect();
        let before = self.clip_lanes.len();
        self.clip_lanes.retain(|l| !l.is_plain() || used.contains(&l.active));
        self.clip_lanes.len() != before
    }

    fn has_empty_lane(&self) -> bool {
        self.clip_lanes.iter().any(|l| l.is_plain() && !self.clips.iter().any(|c| c.take == Some(l.active)))
    }

    /// Refuse a part with a clip on a take of a lane of another kind, or on
    /// a take that no lane of the part has, and a lane whose playing take
    /// is not one of its takes.
    pub(crate) fn check_lanes(&self) -> anyhow::Result<()> {
        for lane in &self.clip_lanes {
            if !lane.has_take(lane.active) {
                anyhow::bail!("lane {} plays take {}, which it does not have", lane.name, lane.active);
            }
        }
        for clip in self.clips.iter() {
            let Some(take) = clip.take else { continue };
            let Some(lane) = self.lane_of_take(take) else {
                anyhow::bail!("clip {} is on take {take}, which no lane of {} has", clip.name, self.name);
            };
            if lane.kind.as_str() != clip.content.kind() {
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

fn fresh(next_id: &mut Id) -> Id {
    let id = *next_id;
    *next_id += 1;
    id
}

impl Project {
    /// Put each clip that is not on a lane of its kind on one (see the
    /// module), looking only at the clips that changed since `before` (the
    /// parts and the master that the last fit saw), or at every clip when
    /// `before` is `None`. True when a clip moved.
    pub(crate) fn fit_lanes(&mut self, before: Option<(&[Arc<Part>], &Arc<Part>)>, next_id: &mut Id) -> bool {
        let mut moved = false;
        let mut old_parts = ById::new(before.map_or(&[][..], |(parts, _)| parts), |p: &Arc<Part>| p.id);
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            let old = match before {
                Some((_, master)) if part.id == MASTER_ID => Some(master),
                Some(_) => old_parts.find(part.id),
                None => None,
            };
            if old.is_some_and(|o| Arc::ptr_eq(o, part)) {
                continue;
            }
            let places = match old {
                Some(old) => part.clips.changed(&old.clips).1,
                None => 0..part.clips.len(),
            };
            let lost = !part.clips.range(places.clone()).all(|c| part.on_its_lane(c));
            if lost {
                moved |= Arc::make_mut(part).fit_lanes(places, next_id);
            }
            if part.has_empty_lane() {
                moved |= Arc::make_mut(part).drop_empty_lanes();
            }
        }
        moved
    }

    /// A copy of the project with each clip on a lane of its kind, made
    /// only when one is not: what a project file writes. New lanes take
    /// ids after the largest id in use.
    pub(crate) fn with_lanes_fitted(&self) -> std::borrow::Cow<'_, Project> {
        let fits = self.all_parts().all(|p| p.clips.iter().all(|c| p.on_its_lane(c)) && !p.has_empty_lane());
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

    #[test]
    fn each_clip_kind_gets_a_lane_with_one_playing_take() {
        let mut p = project_with(vec![midi(2), audio(3), midi(4)]);
        let mut next_id = 10;
        assert!(p.fit_lanes(None, &mut next_id));
        let part = &p.parts[0];
        let kinds: Vec<&str> = part.clip_lanes.iter().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, ["midi", "audio"], "one lane for each kind, in the order of the clips");
        let notes = &part.clip_lanes[0];
        assert_eq!((notes.id, notes.active, notes.name.as_str()), (10, 11, "Notes"));
        let takes: Vec<Option<Id>> = part.clips.iter().map(|c| c.take).collect();
        assert_eq!(takes, [Some(11), Some(13), Some(11)]);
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
        moved.take = Some(99);
        Arc::make_mut(&mut p.parts[0]).clips.push(Arc::new(moved));
        assert!(p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id));
        let takes: Vec<Option<Id>> = p.parts[0].clips.iter().map(|c| c.take).collect();
        assert_eq!(takes, [Some(11), Some(11)]);
        assert_eq!(p.parts[0].clip_lanes.len(), 1, "no new lane: the part has one of its kind");
    }

    #[test]
    fn a_lane_goes_with_its_last_clip_unless_it_has_more_than_the_fit_made() {
        let mut p = project_with(vec![midi(2), audio(3)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        let before = p.clone();
        let part = Arc::make_mut(&mut p.parts[0]);
        part.clips = vec![midi(2)].into();
        Arc::make_mut(&mut part.clip_lanes[0]).meta.insert("ext".into(), json!(1));
        assert!(p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id));
        let names: Vec<&str> = p.parts[0].clip_lanes.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Notes"], "the empty Audio lane goes");
        let before = p.clone();
        Arc::make_mut(&mut p.parts[0]).clips = Vec::<Arc<Clip>>::new().into();
        p.fit_lanes(Some((&before.parts, &before.master)), &mut next_id);
        assert_eq!(p.parts[0].clip_lanes.len(), 1, "a lane with data of its own stays");
    }

    #[test]
    fn a_clip_of_another_kind_on_a_lane_is_refused() {
        let mut p = project_with(vec![midi(2), audio(3)]);
        let mut next_id = 10;
        p.fit_lanes(None, &mut next_id);
        assert!(p.parts[0].check_lanes().is_ok());
        let part = Arc::make_mut(&mut p.parts[0]);
        Arc::make_mut(&mut part.clips[1]).take = Some(11);
        let err = part.check_lanes().unwrap_err().to_string();
        assert_eq!(err, "clip c3 is audio, but lane Notes holds midi clips");
        Arc::make_mut(&mut part.clips[1]).take = Some(50);
        let err = part.check_lanes().unwrap_err().to_string();
        assert_eq!(err, "clip c3 is on take 50, which no lane of Bass has");
    }

    #[test]
    fn a_project_file_gives_new_lanes_ids_after_the_largest_in_use() {
        let p = project_with(vec![midi(2)]);
        let fitted = p.with_lanes_fitted().into_owned();
        assert_eq!(fitted.parts[0].clip_lanes[0].id, 3);
        assert_eq!(fitted.parts[0].clips[0].take, Some(4));
        let again = serde_json::to_value(&*fitted.with_lanes_fitted()).unwrap();
        assert_eq!(again, serde_json::to_value(&fitted).unwrap(), "a fitted project stays as it is");
    }
}
