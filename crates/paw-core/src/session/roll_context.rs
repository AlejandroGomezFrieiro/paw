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
use super::{EPS, PartListOpts, Session};
use crate::model::{Clip, Id, Part, Project};
use crate::painter::{colour_by_place, is_colour};
use crate::view_state::{GROUP_DEPTH, group_of, is_group};

/// A toggle of the window over the choice of the parts.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(rename = "RollContextToggle")]
pub(crate) struct Toggle {
    pub part: Id,
    pub on: bool,
}

/// The colors of the theme that a part takes when it has no color of its
/// own: `paw.theme.hues` and the color of the master.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[schemars(rename = "RollContextTheme")]
pub(crate) struct Theme {
    /// A color for each part in turn, by its place in the part list.
    pub hues: Vec<String>,
    /// The color of the master.
    pub master: String,
}

impl Theme {
    /// The color of `part`, as `paw.draw.colour_of` gives it: its own
    /// color, else the color of the master, else the color of its group,
    /// else the hue of its place. None when the theme has no hues.
    fn colour_of<'a>(&'a self, project: &'a Project, part: &'a Part) -> Option<&'a str> {
        let mut last = part;
        let groups = std::iter::successors(Some(part), |at| group_of(project, at.id()).and_then(|id| project.part(id)).map(|group| &**group));
        for at in groups.take(GROUP_DEPTH) {
            if let Some(own) = at.color.as_deref().filter(|colour| is_colour(colour)) {
                return Some(own);
            }
            if at.id() == project.master.id() {
                return Some(&self.master);
            }
            last = at;
        }
        colour_by_place(None, place(project, last.id()), &self.hues)
    }
}

/// The place of the part `id` in the part list, from 1, or 0.
fn place(project: &Project, id: Id) -> usize {
    project.parts.iter().position(|other| other.id() == id).map_or(0, |at| at + 1)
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
    /// True to show the group of the part of the active clip and the
    /// other members of that group, in place of `only`.
    #[serde(default)]
    pub group: bool,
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
    /// The colors that a part with no color of its own takes.
    pub theme: Theme,
}

/// A part near the roll that has a MIDI clip.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollContextPart")]
pub(crate) struct ContextPart {
    pub id: Id,
    pub name: String,
    /// Its color, as `paw.draw.colour_of` gives it.
    pub color: Option<String>,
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
    /// The color of the part of the active clip.
    pub color: Option<String>,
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

/// The parts of the group of the part `part` among `ids`: the group and
/// its members. Empty when `part` is in no group and is no group.
fn group_parts(project: &Project, part: Id, ids: &[Id]) -> Vec<Id> {
    let Some(group) = group_of(project, part).or_else(|| is_group(project, part).then_some(part)) else {
        return Vec::new();
    };
    ids.iter().copied().filter(|&id| id == group || group_of(project, id) == Some(group)).collect()
}

impl ContextAsk {
    /// True when the notes of `part` show behind the roll, when `only`
    /// names the parts that show before the toggles.
    fn shows(&self, only: Option<&[Id]>, part: &Part, drums: bool) -> bool {
        if let Some(toggle) = self.toggles.iter().find(|toggle| toggle.part == part.id()) {
            return toggle.on;
        }
        (self.drums || !drums) && only.is_none_or(|only| only.contains(&part.id()))
    }

    /// True when `clip` is no clip edited and sounds in the span.
    fn holds(&self, clip: &Clip, edited: &FxHashSet<Id>) -> bool {
        is_midi(clip) && !edited.contains(&clip.id) && clip.start < self.to - EPS && clip.start + clip.length > self.from + EPS
    }
}

impl Session {
    /// The parts near the roll that `ask` gives, in the order of the scope
    /// or of the song (`paw.api.part_list`).
    fn context_parts(&self, ask: &ContextAsk, active_part: Id) -> Vec<ContextPart> {
        let project = &self.doc.project;
        let ids: Vec<Id> = ask.among.clone().unwrap_or_else(|| self.doc.part_ids(&PartListOpts::default()));
        let group = ask.group.then(|| group_parts(project, active_part, &ids));
        let only = group.as_deref().or(ask.only.as_deref());
        ids.iter()
            .filter(|&&id| id != active_part && id != project.master.id())
            .filter_map(|&id| project.part(id))
            .filter(|part| part.clips.iter().any(|clip| is_midi(clip)))
            .map(|part| {
                let drums = super::harmony::is_drums(part);
                ContextPart {
                    id: part.id(),
                    name: part.name.clone(),
                    color: ask.theme.colour_of(project, part).map(str::to_owned),
                    drums,
                    on: ask.shows(only, part, drums),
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

    /// The key of a context: what the window asked for, the colors and
    /// the parts, and what each context clip plays.
    ///
    /// # Errors
    ///
    /// The stacks of a context clip cannot be read.
    fn context_key(&self, ask: &ContextAsk, active_start: f64, color: Option<&str>, parts: &[ContextPart], clips: &[ContextClip<'_>]) -> Result<u64> {
        let mut hash = FxHasher::default();
        (ask.from.to_bits(), ask.to.to_bits(), active_start.to_bits(), ask.max, color).hash(&mut hash);
        for part in parts {
            (part.id, &part.name, &part.color, part.drums, part.on).hash(&mut hash);
        }
        let generations = self.engine.mirror.map.stacks().generations();
        (generations.finished, generations.restacked).hash(&mut hash);
        for ContextClip { clip, part } in clips {
            (clip.id, *part, clip.start.to_bits(), clip.length.to_bits()).hash(&mut hash);
            self.played_key(clip.id).with_context(|| format!("the notes behind the roll: clip {}", clip.id))?.hash(&mut hash);
        }
        Ok(hash.finish() >> 11)
    }

    /// The notes that `clips` play in the span of `ask`, in beats from
    /// `active_start`, at most `ask.max` of them.
    ///
    /// # Errors
    ///
    /// The stacks of a context clip cannot be read.
    fn context_notes(&self, ask: &ContextAsk, active_start: f64, clips: &[ContextClip<'_>]) -> Result<Vec<ContextNote>> {
        let mut notes = Vec::new();
        for ContextClip { clip, part } in clips {
            let range = NoteRange { from: Some((ask.from - clip.start).max(0.0)), to: Some(clip.length.min(ask.to - clip.start)), ..NoteRange::default() };
            let played = self.played_in(clip.id, &range).with_context(|| format!("the notes behind the roll: clip {}", clip.id))?;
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
        Ok(notes)
    }

    /// The context of a window of the roll that asks `ask`. None when its
    /// key is `known`: the caller has it.
    pub(crate) fn roll_context(&self, ask: &ContextAsk, known: Option<u64>) -> Result<Option<RollContext>> {
        let active = self.doc.project.clip(ask.active).with_context(|| format!("no clip {}", ask.active))?;
        let (active_part, _) = self.doc.project.find_clip(ask.active).with_context(|| format!("no clip {}", ask.active))?;
        let color = self.doc.project.part(active_part).and_then(|part| ask.theme.colour_of(&self.doc.project, part));
        let parts = self.context_parts(ask, active_part);
        let clips = self.context_clips(ask, active_part, &parts);
        let key = self.context_key(ask, active.start, color, &parts, &clips)?;
        if known == Some(key) {
            return Ok(None);
        }
        let notes = self.context_notes(ask, active.start, &clips)?;
        Ok(Some(RollContext { key, color: color.map(str::to_owned), parts, notes }))
    }
}

#[cfg(test)]
mod tests;
