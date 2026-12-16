//! The edits of a freeze (`crate::model::freeze`): the clip of its file on the
//! lane `Freeze` of the part, in place of what it renders, and its removal.
//! Each is one edit.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use super::Document;
use crate::model::freeze::{self, Replaces};
use crate::model::provenance::Provenance;
use crate::model::{ClipContent, ClipLane, Id, LaneId, Part, TakeId};

impl Document {
    /// Put the clip of `file` at `place` (start and length in beats) on
    /// the lane `Freeze` of part `part`, with `made` as the provenance of
    /// its take: it replaces `replaces` from now on. A freeze of the same
    /// part or block before goes. The lane is made when the part has
    /// none. The clip goes first in the list of the part, so that where
    /// it covers another clip, the other clip is the one at the cursor.
    /// Gives the name of what is frozen.
    pub(crate) fn freeze_put(&mut self, part: Id, replaces: Replaces, file: PathBuf, place: (f64, f64), made: Provenance) -> Result<String> {
        let t = self.project.part(part).with_context(|| format!("no part {part}: it is gone"))?;
        let name = self.frozen_name(t, replaces)?;
        let lane = freeze::freeze_take(t);
        let new_lane = lane.is_none().then(|| {
            let mut lane = ClipLane::new(LaneId::new(self.new_id()), TakeId::new(self.new_id()), "audio".parse().expect("a kind"));
            lane.name = freeze::LANE.into();
            lane
        });
        let take = lane.or(new_lane.as_ref().map(|l| l.active)).context("a lane of the freeze")?;
        let id = self.new_id();
        self.edit(|p| {
            let t = p.part_mut(part).context("the part was found")?;
            t.clips.retain(|c| freeze::replaces(c) != Some(replaces));
            if let Some(lane) = new_lane {
                t.add_clip_lane(lane);
            }
            let clip = freeze::freeze_clip(id, file, place.0, place.1, made);
            t.clips.insert(0, Arc::new(crate::model::Clip { take: Some(take), ..clip }));
            p.found_clip(id, part, 0);
            Ok(())
        })?;
        Ok(name)
    }

    /// Take away the clip of the freeze of `replaces` on part `part`, and
    /// its lane when it holds no clip then. Gives the name of
    /// what was frozen.
    pub(crate) fn freeze_take(&mut self, part: Id, replaces: Replaces) -> Result<String> {
        let t = self.project.part(part).with_context(|| format!("no part {part}"))?;
        let name = self.frozen_name(t, replaces)?;
        if !t.clips.iter().any(|c| freeze::replaces(c) == Some(replaces)) {
            bail!("{name} is not frozen");
        }
        self.edit(|p| {
            let t = p.part_mut(part).context("the part was found")?;
            let taken: HashSet<TakeId> = t.clips.iter().filter(|c| freeze::replaces(c) == Some(replaces)).filter_map(|c| c.take).collect();
            t.clips.retain(|c| freeze::replaces(c) != Some(replaces));
            let used: HashSet<TakeId> = t.clips.iter().filter_map(|c| c.take).collect();
            let emptied = |lane: &ClipLane| lane.takes.iter().any(|take| taken.contains(&take.id)) && !lane.takes.iter().any(|take| used.contains(&take.id));
            t.lanes.retain(|lane| lane.as_clips().is_none_or(|lane| !emptied(lane)));
            Ok(())
        })?;
        Ok(name)
    }

    /// The name of what a freeze of `replaces` on part `t` freezes: the
    /// part, or the subproject of the block.
    fn frozen_name(&self, t: &Part, replaces: Replaces) -> Result<String> {
        match replaces {
            Replaces::Part => Ok(t.name.clone()),
            Replaces::Block(block) => match self.project.clip(block).map(|c| &c.content) {
                Some(ClipContent::Nest { nest, .. }) => Ok(self.project.nest(*nest).map_or_else(|| "the block".into(), |n| n.name.clone())),
                _ => bail!("no block {block} of a subproject: it is gone"),
            },
        }
    }
}
