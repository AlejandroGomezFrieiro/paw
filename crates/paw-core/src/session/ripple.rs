//! Ripple edits: a stretch of time that goes from parts or comes into
//! them moves what follows. [`Session::arrange_ripple`] moves the clips and
//! the lanes of one part. [`Session::ripple_timeline`] moves the rest of a
//! timeline after the parts of an edit moved: the other parts, the marks,
//! the regions and the tempo map. The rules of each kind of thing are in
//! `model/ripple.rs`.

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::Result;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::Session;
use super::clip_time::EPS;
use crate::events::{KernelEvent, Rippled};
use crate::model::ripple::Ripple;
use crate::model::{Id, NestId};
use crate::rows::WindowTime;

/// `paw.opt.ripple`: what a stretch of time that goes or comes moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RippleMode")]
pub(crate) enum RippleMode {
    /// Nothing moves: a delete leaves a gap, and a paste covers what is
    /// there.
    #[default]
    Off,
    /// The clips and lanes of the parts of the edit move. An edit on every
    /// part of the timeline moves the timeline too.
    Parts,
    /// Every part of the timeline moves, with its marks, its regions and
    /// its tempo map.
    All,
}

impl RippleMode {
    pub(crate) fn is_on(self) -> bool {
        self != RippleMode::Off
    }
}

/// The timeline that an edit is on: the song, or the subproject that its
/// window shows, and the time of the window.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timeline {
    pub nest: Option<NestId>,
    pub time: WindowTime,
}

impl Session {
    /// Move each clip of `part` that starts at or after `from` by `by`
    /// beats, not before the start of the song, and the points of the
    /// part's curve and state lanes by the rules of [`Ripple`]
    /// (`paw.edit.arrange.ripple`).
    pub(crate) fn arrange_ripple(&mut self, part: Id, from: f64, by: f64) -> Result<()> {
        let ripple = Ripple { from, by };
        if ripple.is_empty() {
            return Ok(());
        }
        let moving: Vec<(Id, f64)> =
            self.doc.clips_in_order(part)?.iter().filter(|clip| clip.start >= from - EPS).map(|clip| (clip.id, clip.start)).collect();
        for (id, start) in moving {
            self.clip_patch(id, serde_json::from_value(json!({ "start": (start + by).max(0.0) }))?)?;
        }
        let reach = from + by.min(0.0) - EPS;
        let touches = |points: &[(f64, f64)]| points.last().is_some_and(|&(beat, _)| beat >= reach);
        let lanes = self.doc.project.part(part).is_some_and(|t| t.curve_lanes().any(|lane| touches(&lane.points)));
        if lanes {
            self.doc.edit(|p| {
                for lane in p.part_in(part)?.curve_lanes_mut().filter(|lane| touches(&lane.points)) {
                    Arc::make_mut(lane).ripple(ripple);
                }
                Ok(())
            })?;
        }
        self.doc.emit(KernelEvent::Rippled(Rippled { from, by, part: Some(part), nest: None }));
        Ok(())
    }

    /// After the parts `rippled` of an edit moved by `from` and `by`, move
    /// the rest of the timeline as `mode` says: with [`RippleMode::All`],
    /// or when `rippled` holds each part of the timeline. Each other part
    /// of the timeline (its master too) loses the time that goes, or is
    /// cut where time comes, and moves. Then the marks, the regions and the
    /// tempo map of the timeline move. Gives whether the timeline moved.
    pub(crate) fn ripple_timeline(&mut self, mode: RippleMode, timeline: Timeline, rippled: &[Id], from: f64, by: f64) -> Result<bool> {
        let ripple = Ripple { from, by };
        if !mode.is_on() || ripple.is_empty() || rippled.is_empty() {
            return Ok(false);
        }
        let project = &self.doc.project;
        let master = match timeline.nest {
            Some(nest) => project.nest(nest).map(|n| n.master),
            None => Some(project.master.id()),
        };
        let members: Vec<Id> = project.parts.iter().filter(|t| t.nest == timeline.nest).map(|t| t.id()).collect();
        let done: HashSet<Id> = rippled.iter().copied().collect();
        let every = members.iter().filter(|&&id| Some(id) != master).all(|id| done.contains(id));
        if mode == RippleMode::Parts && !every {
            return Ok(false);
        }
        let rest: Vec<Id> = members.into_iter().chain(master.filter(|_| timeline.nest.is_none())).filter(|id| !done.contains(id)).collect();
        let cut = (from + by.min(0.0), from);
        for part in rest {
            self.arrange_clear(part, cut, None, timeline.time)?;
            self.arrange_ripple(part, from, by)?;
        }
        self.doc.edit(|p| {
            match timeline.nest {
                Some(nest) => {
                    if let Some(nest) = p.nest_mut(nest) {
                        nest.ripple(ripple);
                    }
                }
                None => {
                    p.ripple_tempo(ripple);
                    let map = p.tempo_map().clone();
                    p.markings.ripple(ripple, Some(&map));
                }
            }
            Ok(())
        })?;
        let nest = timeline.nest.map(|n| n.0);
        self.doc.emit(KernelEvent::Rippled(Rippled { from, by, part: None, nest }));
        Ok(true)
    }
}
