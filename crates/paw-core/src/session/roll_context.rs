//! The context of a window of the piano roll: the parts near the roll and
//! the notes of their MIDI clips that sound behind the notes that the
//! window edits (ADR 0153, decision 4). `paw.roll_clips` reads it in one
//! call, with a key that tells it when its copy is still true.

use std::hash::{Hash, Hasher};

use anyhow::{Context as _, Result};
use rustc_hash::{FxHashSet, FxHasher};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::notes::NoteRange;
use super::{EPS, Session};
use crate::model::{Clip, Id, Part};

/// A toggle of the window over the choice of the parts.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(rename = "RollContextToggle")]
pub(crate) struct Toggle {
    pub part: Id,
    pub on: bool,
}

/// What a window of the roll asks for.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(rename = "RollContextAsk")]
pub(crate) struct ContextAsk {
    /// The active clip of the window.
    pub active: Id,
    /// The clips that the window edits. Their notes are not context.
    #[serde(default)]
    pub edited: Vec<Id>,
    /// The span of the clips edited, in beats of the song.
    pub from: f64,
    pub to: f64,
    /// The parts whose notes show before the toggles, or nil for each
    /// part that `drums` lets show.
    #[serde(default)]
    pub only: Option<Vec<Id>>,
    /// True when the notes of a drum part can show.
    #[serde(default)]
    pub drums: bool,
    /// The toggles of the window, which win over `only` and `drums`.
    #[serde(default)]
    pub toggles: Vec<Toggle>,
    /// The parts of the scope of the window in order, or nil for the
    /// parts of the song.
    #[serde(default)]
    pub among: Option<Vec<Id>>,
    /// The most notes to give.
    pub max: usize,
}

/// A part near the roll that has a MIDI clip.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollContextPart")]
pub(crate) struct ContextPart {
    pub id: Id,
    pub name: String,
    /// Its own color, if it has one.
    pub color: Option<String>,
    /// Its place in the list of all parts, from 1.
    pub index: usize,
    pub drums: bool,
    /// True when its notes show behind the roll.
    pub on: bool,
}

/// A note behind the roll, in beats from the start of the active clip.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollContextNote")]
pub(crate) struct ContextNote {
    pub pitch: u8,
    pub start: f64,
    pub length: f64,
    pub velocity: u8,
    pub clip: Id,
    pub part: Id,
}

/// The context of a window of the roll.
#[derive(Debug, Default, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollContext")]
pub(crate) struct RollContext {
    /// Another key is another context. It fits in a Lua number.
    pub key: u64,
    /// The parts near the roll, but not the part of the active clip.
    pub parts: Vec<ContextPart>,
    /// The notes that sound behind the roll, at most `max`, the notes of
    /// the part of the active clip first.
    pub notes: Vec<ContextNote>,
}

/// A clip whose notes are context, on the part `part`.
struct ContextClip<'a> {
    clip: &'a Clip,
    part: Id,
}

fn is_midi(clip: &Clip) -> bool {
    clip.content.kind() == "midi"
}

impl ContextAsk {
    /// True when the notes of `part` show behind the roll.
    fn shows(&self, part: &Part, drums: bool) -> bool {
        if let Some(toggle) = self.toggles.iter().find(|toggle| toggle.part == part.id()) {
            return toggle.on;
        }
        (self.drums || !drums) && self.only.as_ref().is_none_or(|only| only.contains(&part.id()))
    }

    /// True when `clip` is no clip edited and sounds in the span.
    fn holds(&self, clip: &Clip, edited: &FxHashSet<Id>) -> bool {
        is_midi(clip) && !edited.contains(&clip.id) && clip.start < self.to - EPS && clip.start + clip.length > self.from + EPS
    }
}

impl Session {
    /// The parts near the roll that `ask` gives, in the order of the scope
    /// or of the song.
    fn context_parts(&self, ask: &ContextAsk, active_part: Id) -> Vec<ContextPart> {
        let project = &self.doc.project;
        let ids: Vec<Id> = ask.among.clone().unwrap_or_else(|| project.place_parts(None).map(|part| part.id()).collect());
        ids.into_iter()
            .filter(|&id| id != active_part && id != project.master.id())
            .filter_map(|id| project.part(id))
            .filter(|part| part.clips.iter().any(|clip| is_midi(clip)))
            .map(|part| {
                let drums = super::harmony::is_drums(part);
                ContextPart {
                    id: part.id(),
                    name: part.name.clone(),
                    color: part.color.clone(),
                    index: project.parts.iter().position(|other| other.id() == part.id()).map_or(0, |at| at + 1),
                    drums,
                    on: ask.shows(part, drums),
                }
            })
            .collect()
    }

    /// The clips whose notes sound behind the roll: those of the part of
    /// the active clip, then those of each part that shows, each part in
    /// the order of the start of its clips.
    fn context_clips<'a>(&'a self, ask: &ContextAsk, active_part: Id, parts: &[ContextPart]) -> Vec<ContextClip<'a>> {
        let edited: FxHashSet<Id> = ask.edited.iter().copied().chain([ask.active]).collect();
        let shown = std::iter::once(active_part).chain(parts.iter().filter(|part| part.on).map(|part| part.id));
        shown
            .filter_map(|id| self.doc.project.part(id))
            .flat_map(|part| {
                Self::clips_in(part, None)
                    .into_iter()
                    .filter(|clip| ask.holds(clip, &edited))
                    .map(move |clip| ContextClip { clip: clip.as_ref(), part: part.id() })
            })
            .collect()
    }

    /// The key of a context: what the window asked for, the parts, and
    /// what each context clip plays.
    fn context_key(&self, ask: &ContextAsk, active_start: f64, parts: &[ContextPart], clips: &[ContextClip<'_>]) -> u64 {
        let mut hash = FxHasher::default();
        (ask.from.to_bits(), ask.to.to_bits(), active_start.to_bits(), ask.max).hash(&mut hash);
        for part in parts {
            (part.id, &part.name, &part.color, part.index, part.drums, part.on).hash(&mut hash);
        }
        let generations = self.engine.mirror.map.stacks().generations();
        (generations.finished, generations.restacked).hash(&mut hash);
        for ContextClip { clip, part } in clips {
            (clip.id, *part, clip.start.to_bits(), clip.length.to_bits()).hash(&mut hash);
            self.played_key(clip.id).ok().hash(&mut hash);
        }
        hash.finish() >> 11
    }

    /// The notes that `clips` play in the span of `ask`, in beats from
    /// `active_start`, at most `ask.max` of them.
    fn context_notes(&self, ask: &ContextAsk, active_start: f64, clips: &[ContextClip<'_>]) -> Vec<ContextNote> {
        let mut notes = Vec::new();
        for ContextClip { clip, part } in clips {
            let range = NoteRange { from: Some((ask.from - clip.start).max(0.0)), to: Some(clip.length.min(ask.to - clip.start)), ..NoteRange::default() };
            let Ok(played) = self.played_in(clip.id, &range) else { continue };
            let shift = clip.start - active_start;
            let inside = played.into_iter().filter(|note| note.start >= -EPS && note.start < clip.length - EPS);
            notes.extend(inside.take(ask.max.saturating_sub(notes.len())).map(|note| ContextNote {
                pitch: note.pitch,
                start: note.start + shift,
                length: note.length.min(clip.length - note.start),
                velocity: note.velocity.0,
                clip: clip.id,
                part: *part,
            }));
        }
        notes
    }

    /// The context of a window of the roll that asks `ask`. None when its
    /// key is `known`: the caller has it.
    pub(crate) fn roll_context(&self, ask: &ContextAsk, known: Option<u64>) -> Result<Option<RollContext>> {
        let active = self.doc.project.clip(ask.active).with_context(|| format!("no clip {}", ask.active))?;
        let (active_part, _) = self.doc.project.find_clip(ask.active).with_context(|| format!("no clip {}", ask.active))?;
        let parts = self.context_parts(ask, active_part);
        let clips = self.context_clips(ask, active_part, &parts);
        let key = self.context_key(ask, active.start, &parts, &clips);
        if known == Some(key) {
            return Ok(None);
        }
        let notes = self.context_notes(ask, active.start, &clips);
        Ok(Some(RollContext { key, parts, notes }))
    }
}

#[cfg(test)]
mod tests;
