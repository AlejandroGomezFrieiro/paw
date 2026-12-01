//! Cues: a clip kept off the timeline played on a part from a boundary,
//! in place of the part's timeline, until it is stopped or the part goes
//! back to its timeline.
//!
//! A cue clip is a clip like any other (its notes are edited with the same
//! calls, it is saved and undone with the project) kept in `Part::cues`.
//! It starts at 0 and repeats every `length` beats while it plays. Cueing
//! is a message to the engine, which starts the clip on the next boundary
//! of its quantize, to the frame (`paw_engine::launch`); the engine does
//! the timing, so a busy kernel never starts a clip late. What plays is
//! read back from the engine and never kept here: it is not part of the
//! project or of undo. A render plays the timeline, since a fresh engine
//! has nothing cued; a script that wants a performance in a render writes
//! it into the timeline first (`extensions/launcher` captures one).
//!
//! What cues are for is the business of extensions: the clip launcher
//! (`extensions/launcher`) keeps its grid of slots and scenes in the clips'
//! and the project's `meta`, and cues them. Live looping, cue points or a
//! step sequencer can use the same calls.

use anyhow::{Context, Result, bail};
use paw_engine::Msg;
use paw_engine::launch::{Launch, Target};
use serde::{Deserialize, Serialize};

use super::Session;
use crate::model::{Id, Quantize};

/// One part's cue, from a script: `{ part =, clip = }` plays a clip of
/// the part's cues, `{ part =, stop = true }` has the part play nothing,
/// and `{ part =, timeline = true }` has it play its timeline again.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Cue")]
pub(crate) struct CueOpts {
    pub part: Id,
    #[serde(default)]
    pub clip: Option<Id>,
    #[serde(default)]
    pub stop: bool,
    #[serde(default)]
    pub timeline: bool,
    /// The boundary it waits for: a bar when not given.
    #[serde(default)]
    pub quantize: Option<Quantize>,
    /// Take over where the clip that plays had got to in its loop.
    #[serde(default)]
    pub legato: bool,
    /// The beat the clip's loop counts from, as if it had played since then.
    #[serde(default)]
    pub from: Option<f64>,
}

/// What a part plays, as the engine last said (`paw.api.cue_state`): the
/// clip of its cues that it plays, or `stopped`, or neither for its
/// timeline; and what is queued, on the beat `at`.
#[derive(Debug, Default, Serialize, schemars::JsonSchema)]
pub(crate) struct CueState {
    pub part: Id,
    /// The beat that it began to play on.
    pub since: f64,
    /// The id of the cue clip that it plays.
    pub clip: Option<Id>,
    /// Beats into the loop of that clip.
    pub phase: Option<f64>,
    /// The length of that clip.
    pub length: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// What plays next: the id of a cue clip, `"stop"` or `"timeline"`.
    #[schemars(extend("x-teal" = "integer | string"))]
    pub queued: Option<Queued>,
    pub at: Option<f64>,
}

/// What a part plays next: a clip of its cues, or a word (`stop`,
/// `timeline`).
#[derive(Debug, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
pub(crate) enum Queued {
    Clip(Option<Id>),
    Word(&'static str),
}

impl Session {
    /// A part's clips off the timeline, without their notes.
    pub(crate) fn cue_list(&self, part: Id) -> Result<Vec<super::ClipView<'_>>> {
        let t = self
            .doc.project
            .part(part)
            .with_context(|| format!("no part {part}"))?;
        Ok(t.cues
            .iter()
            .map(|c| {
                let mut view = super::clip_json(c, part, self.files_there.after(self.doc.changes(), self.clock.now));
                view.cue = Some(true);
                view.link = self.doc.project.link_name(c);
                view
            })
            .collect())
    }


    /// Cue clips, stop parts or send them back to their timelines: every
    /// part asked for on the boundary of its quantize, all timed together.
    pub(crate) fn cue(&mut self, asked: Vec<CueOpts>) -> Result<()> {
        // The engine must hold the cue clips as they are now.
        self.flush();
        let mut launches = Vec::with_capacity(asked.len());
        for opts in asked {
            if self.doc.project.part(opts.part).is_none() {
                bail!("no part {}", opts.part);
            }
            let Some(slot) = self.engine.mirror.map.part_slot(opts.part) else {
                continue;
            };
            let target = match (opts.clip, opts.stop, opts.timeline) {
                (Some(clip), false, false) => {
                    let row = self.engine.mirror.map.cue_row(opts.part, clip).with_context(|| {
                        if self.doc.project.find_cue_clip(clip).is_some() {
                            format!("clip {clip} is off the timeline of another part")
                        } else {
                            format!("clip {clip} is not off the timeline of part {}", opts.part)
                        }
                    })?;
                    Target::Slot(row)
                }
                (None, true, false) => Target::Stop,
                (None, false, true) => Target::Arrangement,
                _ => bail!("a cue names one of `clip`, `stop` or `timeline`"),
            };
            launches.push(Launch {
                part: slot,
                target,
                quantize: opts.quantize.unwrap_or(Quantize::Bar).engine(),
                legato: opts.legato,
                from: opts.from,
            });
        }
        if !launches.is_empty() {
            self.engine.handle.send(Msg::Launch(launches.into()));
        }
        Ok(())
    }

    /// Every part back to its timeline at once, with nothing queued: for
    /// a project just opened, whose parts may sit where another's were.
    pub(super) fn cue_reset(&mut self) {
        let launches: Vec<Launch> = self
            .doc.project
            .parts
            .iter()
            .filter_map(|t| self.engine.mirror.map.part_slot(t.id()))
            .map(|part| Launch {
                part,
                target: Target::Arrangement,
                quantize: paw_types::Quantize::Off,
                legato: false,
                from: None,
            })
            .collect();
        if !launches.is_empty() {
            self.engine.handle.send(Msg::Launch(launches.into()));
        }
    }

    /// What each part plays, as the engine last said.
    pub(crate) fn cue_state(&self) -> Vec<CueState> {
        let mut out = Vec::new();
        for part in &self.doc.project.parts {
            let Some(state) = self
                .engine.mirror.map
                .part_slot(part.id())
                .and_then(|slot| self.engine.handle.shared.launch(slot))
            else {
                continue;
            };
            let cue_clip = |row| self.engine.mirror.map.cue_clip(part.id(), row);
            let mut view = CueState { part: part.id(), since: state.since, ..CueState::default() };
            match state.playing {
                Target::Slot(row) => {
                    let id = cue_clip(row);
                    view.clip = id;
                    view.phase = Some(state.phase);
                    view.length = id.and_then(|id| part.cues.iter().find(|c| c.id == id)).map(|c| c.length);
                }
                Target::Stop => view.stopped = true,
                Target::Arrangement => {}
            }
            if let Some((target, at)) = state.queued {
                view.queued = Some(match target {
                    Target::Slot(row) => Queued::Clip(cue_clip(row)),
                    Target::Stop => Queued::Word("stop"),
                    Target::Arrangement => Queued::Word("timeline"),
                });
                view.at = Some(at);
            }
            out.push(view);
        }
        out
    }
}
