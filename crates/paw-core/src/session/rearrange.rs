//! The rearrange of a timeline (`paw.time.rearrange`): the time from
//! `from` to `to` goes, and a row of pieces of the old time takes its
//! place. [`Session::rearrange`] cuts and moves the clips of each part of
//! the timeline, then the lanes, then the marks, the regions, the key
//! changes and the tempo map. The rules of each kind are in
//! `model/rearrange.rs`.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Result, anyhow, bail, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{ClipSnapshot, EPS, Session, Timeline};
use crate::events::{KernelEvent, Rearranged};
use crate::model::rearrange::{Carried, Placed, Plan, Refusal};
use crate::model::{Id, Markings};
use crate::rows::WindowTime;

/// What a rearrange moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RearrangeCarry")]
pub(crate) enum Carry {
    /// The clips, the lanes, the marks, the regions, the key changes and
    /// the tempo map.
    #[default]
    All,
    /// The clips and the lanes only.
    Parts,
}

/// What one piece put at its new place.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PieceMoved {
    pub clips: usize,
    pub parts: usize,
    pub carried: Carried,
}

/// The clips of one part as the plan uses them, read before the part
/// changes.
#[derive(Default)]
struct ClipUses {
    /// The clips of the time that goes that the first piece that holds
    /// them moves, and their new starts.
    moves: Vec<(Id, f64)>,
    /// The clips after the time that goes.
    after: Vec<(Id, f64)>,
    /// The clips of the time that goes that no piece holds.
    gone: Vec<Id>,
    /// For each piece, the copies that it puts, each from its new start.
    copies: Vec<Vec<ClipSnapshot>>,
    /// For each piece, the count of its clips on the part.
    counts: Vec<usize>,
}

impl Session {
    /// Rearrange the timeline `timeline` by the plan. With [`Carry::All`],
    /// the [`Refusal`] of the plan (a region that a piece edge cuts, a
    /// stretch with no key that would take one) stops it before anything
    /// changes, and is the result. With `only`, just those parts move, and
    /// the carry is [`Carry::Parts`]. Else gives what each piece moved.
    ///
    /// # Errors
    ///
    /// A part of `only` that is not on the timeline, and `only` with
    /// [`Carry::All`]: the time of a song has no piece for some parts.
    pub(crate) fn rearrange(
        &mut self,
        plan: &Plan,
        carry: Carry,
        only: Option<&[Id]>,
        timeline: Timeline,
    ) -> Result<std::result::Result<Vec<PieceMoved>, Refusal>> {
        let parts = self.chosen_parts(carry, only, timeline)?;
        if carry == Carry::All
            && let Err(refusal) = self.refusal_of(plan, timeline)?
        {
            return Ok(Err(refusal));
        }
        let nest = timeline.nest.map(|n| n.0);
        self.doc.emit(KernelEvent::Rearranged(Rearranged { from: plan.from(), to: plan.to(), pieces: plan.pieces().to_vec(), parts: only.map(<[Id]>::to_vec), nest }));
        let mut moved = vec![PieceMoved::default(); plan.pieces().len()];
        for part in parts {
            let counts = self.rearrange_clips(part, plan, timeline.time)?;
            for (moved, count) in moved.iter_mut().zip(counts) {
                moved.clips += count;
                moved.parts += usize::from(count > 0);
            }
            self.rearrange_lanes(part, plan)?;
        }
        if carry == Carry::All {
            let carried = self.doc.edit(|p| match timeline.nest {
                Some(id) => p.nest_mut(id).ok_or_else(|| anyhow!("no subproject {}", id.0))?.rearrange(plan).map_err(|cut| anyhow!("{cut}")),
                None => p.rearrange_time(plan).map_err(|cut| anyhow!("{cut}")),
            })?;
            for (moved, carried) in moved.iter_mut().zip(carried) {
                moved.carried = carried;
            }
        }
        Ok(Ok(moved))
    }

    /// The [`Refusal`] of the plan on the timeline, with the key of the
    /// song or of the nest before its first key change.
    fn refusal_of(&self, plan: &Plan, timeline: Timeline) -> Result<std::result::Result<(), Refusal>> {
        let project = &self.doc.project;
        let (markings, key): (&Markings, Option<String>) = match timeline.nest {
            Some(id) => {
                let nest = project.nest(id).ok_or_else(|| anyhow!("no subproject {}", id.0))?;
                (&nest.markings, nest.key())
            }
            None => (&project.markings, project.key.clone()),
        };
        Ok(markings.refusal(plan, key.as_ref()))
    }

    /// The parts that a rearrange moves: those of `only`, else each part of
    /// the timeline.
    fn chosen_parts(&self, carry: Carry, only: Option<&[Id]>, timeline: Timeline) -> Result<Vec<Id>> {
        let parts = self.parts_of(timeline);
        let Some(only) = only else { return Ok(parts) };
        ensure!(carry == Carry::Parts, "a rearrange of some parts cannot carry the time: use carry = \"parts\"");
        if let Some(stray) = only.iter().find(|id| !parts.contains(id)) {
            bail!("no part {stray} on this timeline");
        }
        Ok(parts.into_iter().filter(|id| only.contains(id)).collect())
    }

    /// The parts of the timeline: the song's with its master, or the parts
    /// of the nest with the master of the nest.
    fn parts_of(&self, timeline: Timeline) -> Vec<Id> {
        let project = &self.doc.project;
        let members = project.parts.iter().filter(|t| t.nest == timeline.nest).map(|t| t.id());
        let master = timeline.nest.is_none().then(|| project.master.id());
        members.chain(master).collect()
    }

    /// Cut the clips of `part` at the edges of the plan in the time that
    /// goes, then move, copy and remove them by the plan. A clip that one
    /// piece holds whole keeps its id. Gives the count of clips of each
    /// piece.
    fn rearrange_clips(&mut self, part: Id, plan: &Plan, time: WindowTime) -> Result<Vec<usize>> {
        for cut in plan.cuts() {
            self.arrange_clear(part, (cut, cut), None, time)?;
        }
        let uses = self.clip_uses(part, plan, time)?;
        for &id in &uses.gone {
            self.doc.clip_remove(id)?;
        }
        for &(id, start) in uses.moves.iter().chain(&uses.after) {
            self.clip_patch(id, serde_json::from_value(json!({ "start": start }))?)?;
        }
        for (placed, copies) in plan.placed().zip(&uses.copies) {
            self.paste_clips(copies, placed.at, part)?;
        }
        Ok(uses.counts)
    }

    /// How the plan uses each clip of `part`, read before anything moves.
    fn clip_uses(&self, part: Id, plan: &Plan, time: WindowTime) -> Result<ClipUses> {
        let clips: Vec<(Id, f64, f64)> = self.doc.clips_in_order(part)?.iter().map(|c| (c.id, c.start, c.start + c.length)).collect();
        let mut uses = ClipUses::default();
        let mut used = HashSet::new();
        for placed in plan.placed() {
            let mut copies = Vec::new();
            let mut count = 0;
            let (inner_from, inner_to) = (placed.piece.from.max(plan.from()), placed.piece.to.min(plan.to()));
            let inner = clips.iter().filter(|&&(_, start, _)| start >= inner_from - EPS && start < inner_to - EPS);
            for &(id, start, end) in inner {
                count += 1;
                if used.insert(id) {
                    uses.moves.push((id, placed.beat(start)));
                } else if let Some(mut snap) = self.clip_piece(id, (start, end), true, time)? {
                    snap.fields.start = Some(start - placed.piece.from);
                    copies.push(snap);
                }
            }
            for span in outer_spans(placed, plan) {
                for mut snap in self.arrange_copy(part, span, time)? {
                    snap.fields.start = Some(snap.fields.start.unwrap_or(0.0) + span.0 - placed.piece.from);
                    copies.push(snap);
                    count += 1;
                }
            }
            uses.copies.push(copies);
            uses.counts.push(count);
        }
        for &(id, start, _) in &clips {
            if plan.is_after(start) {
                uses.after.push((id, start + plan.by()));
            } else if plan.is_inside(start) && !used.contains(&id) {
                uses.gone.push(id);
            }
        }
        Ok(uses)
    }

    /// Rearrange the points of each curve and state lane of `part`.
    fn rearrange_lanes(&mut self, part: Id, plan: &Plan) -> Result<()> {
        let has_points = self.doc.project.part(part).is_some_and(|t| t.curve_lanes().any(|lane| !lane.points.is_empty()));
        if !has_points {
            return Ok(());
        }
        self.doc.edit(|p| {
            for lane in p.part_in(part)?.curve_lanes_mut().filter(|lane| !lane.points.is_empty()) {
                Arc::make_mut(lane).rearrange(plan);
            }
            Ok(())
        })
    }
}

/// The spans of a piece outside the time that goes: their clips stay, and
/// the piece puts copies of them.
fn outer_spans(placed: Placed, plan: &Plan) -> Vec<(f64, f64)> {
    let piece = placed.piece;
    let before = (piece.from, piece.to.min(plan.from()));
    let after = (piece.from.max(plan.to()), piece.to);
    [before, after].into_iter().filter(|&(from, to)| to - from > EPS).collect()
}

#[cfg(test)]
mod props;
