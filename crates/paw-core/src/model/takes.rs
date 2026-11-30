//! The takes of a clip: the versions of what it plays (ADR 0026, and the
//! ADR on takes in the kernel).
//!
//! A clip with takes plays one of them, and that content is the clip's own
//! ([`Clip::content`]). The other takes keep their content here, of the
//! clip's kind: notes and moves, a sound file, a block of a subproject, or
//! the content of a custom kind. A step to another take swaps two contents,
//! so it copies no note, and it is one edit.
//!
//! Each piece of a comp keeps all the takes of the clip, lined up from the
//! start of the piece. A cut gives each piece the notes of each take that
//! start in it ([`ClipTakes::piece`]), each note whole: the run of the
//! pieces decides where a note stops (`model/comps.rs`).

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::{Clip, ClipContent, Control, Id, Note, Notes};

/// Beats under which two starts count as the same beat.
const SAME_BEAT: f64 = 1e-9;

/// The takes of a clip. Always two or more: a clip with one take has none.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipTakes {
    /// The take that plays, from 0. Its content is the clip's own, and its
    /// entry holds none.
    pub active: usize,
    /// The clip's offset into its content (seconds of its file, or beats of
    /// its subproject or of its data) when the offsets of the other takes
    /// were written. A trim or a slip moves the clip's offset, and the
    /// offsets of the other takes move by as much, so they stay lined up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<f64>,
    pub list: Vec<ClipTake>,
}

/// One take of a clip.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipTake {
    pub name: String,
    /// The seed that a producer made the take with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// How a producer made the take: a derived take. `None` for a take that
    /// was recorded or made by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<Recipe>,
    /// What the take plays, as the clip would hold it. `None` only for the
    /// take that plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ClipContent>,
}

/// How a producer made a derived take: the producer, the clip whose notes
/// it read (the source), and the stamp of those notes then, as
/// `paw.api.clip_get` gives it. The provenance of the producers replaces it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "TakeRecipe")]
pub struct Recipe {
    pub producer: String,
    pub source: Id,
    pub stamp: f64,
}

/// A take as `paw.api.clip_get` gives it: no content.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "TakeEntry")]
pub(crate) struct TakeView<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recipe: Option<&'a Recipe>,
}

/// The takes of a clip as `paw.api.clip_get` gives them: the take that
/// plays, from 1, and the list.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ClipTakes")]
pub(crate) struct TakesView<'a> {
    active: usize,
    list: Vec<TakeView<'a>>,
}

impl ClipTakes {
    pub(crate) fn view(&self) -> TakesView<'_> {
        TakesView {
            active: self.active + 1,
            list: self
                .list
                .iter()
                .map(|t| TakeView { name: &t.name, seed: t.seed, recipe: t.recipe.as_ref() })
                .collect(),
        }
    }

    /// Refuse takes that break the rules of the module: fewer than two, an
    /// active take out of the list or with content, another take with no
    /// content or with content of another kind than `kind`.
    pub(crate) fn check(&self, kind: &str) -> Result<()> {
        if self.list.len() < 2 {
            bail!("a clip with takes has two or more");
        }
        if self.active >= self.list.len() {
            bail!("the clip has {} takes, not {}", self.list.len(), self.active + 1);
        }
        for (i, take) in self.list.iter().enumerate() {
            match (&take.content, i == self.active) {
                (Some(_), true) => bail!("take {} plays: its content is the clip's own", i + 1),
                (None, false) => bail!("take {} has no content", i + 1),
                (Some(content), false) if content.kind() != kind => {
                    bail!("take {} holds a {} clip in a {kind} clip", i + 1, content.kind())
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The takes of the piece of a clip from beat `from` to `to` of the
    /// clip: what a cut gives each side. For notes, each take keeps those
    /// that start in the piece, counted from its start and each whole, and
    /// the moves of those notes (by the owner rule of `carry::owners`) and
    /// the moves of no note in the piece. A looped clip gives each piece
    /// all its notes and moves, moved by `shift` (the shift of its repeats).
    /// Other kinds keep their content: the offset of the piece tells where
    /// it is in it (`origin`).
    pub(crate) fn piece(&self, from: f64, to: f64, shift: Option<f64>) -> ClipTakes {
        let mut out = self.clone();
        for take in &mut out.list {
            if let Some(ClipContent::Midi { notes, controls }) = &mut take.content {
                let (new_notes, new_controls) = match shift {
                    Some(by) => (moved(notes.iter(), by), controls.iter().map(|c| moved_control(c, by)).collect()),
                    None => cut_notes(notes, controls, from, to),
                };
                notes.assign(new_notes);
                *controls = new_controls;
            }
        }
        out
    }

    /// Move the notes and moves of each other MIDI take by `by` beats, as a
    /// trim of the clip's start or a slip moves its own.
    pub(crate) fn shift(&mut self, by: f64) {
        for take in &mut self.list {
            if let Some(ClipContent::Midi { notes, controls }) = &mut take.content {
                notes.assign(moved(notes.iter(), by));
                for control in controls.iter_mut() {
                    control.start += by;
                }
            }
        }
    }

    /// Add the takes of the clip `next`, `length` beats after the start of
    /// this one, to the takes of this one: a join of two pieces side by
    /// side. Both have the same count of takes.
    pub(crate) fn join(&mut self, next: &ClipTakes, length: f64) -> Result<()> {
        if next.list.len() != self.list.len() || next.active != self.active {
            bail!("only pieces that play the same take of the same takes join");
        }
        for (take, more) in self.list.iter_mut().zip(&next.list) {
            if let (
                Some(ClipContent::Midi { notes, controls }),
                Some(ClipContent::Midi { notes: their_notes, controls: their_controls }),
            ) = (&mut take.content, &more.content)
            {
                let mut all = notes.to_vec();
                all.extend(moved(their_notes.iter(), length));
                all.sort_by(|a, b| a.start.total_cmp(&b.start));
                notes.assign(all);
                controls.extend(their_controls.iter().map(|c| moved_control(c, length)));
                controls.sort_by(|a, b| a.start.total_cmp(&b.start));
            }
        }
        Ok(())
    }

    /// Whether the notes of each other take lie within a clip `length`
    /// beats long.
    pub(crate) fn within(&self, length: f64) -> bool {
        self.list.iter().all(|take| match &take.content {
            Some(ClipContent::Midi { notes, .. }) => notes_within(notes, length),
            _ => true,
        })
    }
}

/// Whether every note lies within a clip `length` beats long: notes hidden
/// past an edge would show if the clip were joined to another.
pub(crate) fn notes_within(notes: &Notes, length: f64) -> bool {
    notes.iter().all(|n| n.start >= -SAME_BEAT && n.start < length - SAME_BEAT)
}

fn moved<'a>(notes: impl Iterator<Item = &'a Note>, by: f64) -> Vec<Note> {
    notes.map(|n| Note { start: n.start + by, ..n.clone() }).collect()
}

fn moved_control(control: &Control, by: f64) -> Control {
    Control { start: control.start + by, ..control.clone() }
}

/// The notes that start from `from` to `to` (beats of the clip), each whole,
/// and the moves that belong there, all counted from `from`.
fn cut_notes(notes: &Notes, controls: &[Control], from: f64, to: f64) -> (Vec<Note>, Vec<Control>) {
    let inside = |at: f64| at >= from - SAME_BEAT && at < to - SAME_BEAT;
    let kept = notes.iter().filter(|n| inside(n.start)).map(|n| Note { start: n.start - from, ..n.clone() }).collect();
    let owners: std::collections::HashMap<usize, f64> =
        super::owners(notes, controls).into_iter().map(|(place, note)| (place, note.start)).collect();
    let moves = controls
        .iter()
        .enumerate()
        .filter(|(i, c)| inside(owners.get(i).copied().unwrap_or(c.start)))
        .map(|(_, c)| moved_control(c, -from))
        .collect();
    (kept, moves)
}

/// The offset of a content into its source: seconds of a sound file, or
/// beats of a subproject or of a custom clip's data. `None` for notes.
pub(crate) fn offset_of(content: &ClipContent) -> Option<f64> {
    match content {
        ClipContent::Audio { offset, .. } | ClipContent::Nest { offset, .. } => Some(*offset),
        ClipContent::Custom(custom) => Some(custom.offset),
        ClipContent::Midi { .. } => None,
    }
}

fn set_offset(content: &mut ClipContent, to: f64) {
    match content {
        ClipContent::Audio { offset, .. } => *offset = to.max(0.0),
        ClipContent::Nest { offset, .. } => *offset = to,
        ClipContent::Custom(custom) => custom.offset = to,
        ClipContent::Midi { .. } => {}
    }
}

impl Clip {
    /// How far the clip's offset moved since the offsets of its other takes
    /// were written.
    fn take_shift(&self, takes: &ClipTakes) -> f64 {
        match (offset_of(&self.content), takes.origin) {
            (Some(now), Some(origin)) => now - origin,
            _ => 0.0,
        }
    }

    /// The content of take `index` (from 0), as the clip would play it if
    /// that take played: the clip's own for the take that plays.
    pub(crate) fn take_content(&self, index: usize) -> Result<ClipContent> {
        let takes = self.takes.as_deref().context("the clip has no other takes")?;
        let take = takes.list.get(index).with_context(|| format!("the clip has {} takes", takes.list.len()))?;
        let Some(content) = &take.content else {
            return Ok(self.content.clone());
        };
        let mut content = content.clone();
        if let Some(offset) = offset_of(&content) {
            set_offset(&mut content, offset + self.take_shift(takes));
        }
        Ok(content)
    }

    /// Play take `index` (from 0): its content and the clip's swap places.
    /// The offsets of the other takes are written as they are now.
    pub(crate) fn select_take(&mut self, index: usize) -> Result<()> {
        let Some(takes) = self.takes.as_mut() else { bail!("the clip has no other takes") };
        let count = takes.list.len();
        if index >= count {
            bail!("the clip has {count} takes");
        }
        if index == takes.active {
            return Ok(());
        }
        let shift = match (offset_of(&self.content), takes.origin) {
            (Some(now), Some(origin)) => now - origin,
            _ => 0.0,
        };
        let takes = Arc::make_mut(takes);
        let mut content = takes.list[index].content.take().context("a take has no content")?;
        for take in &mut takes.list {
            if let Some(other) = &mut take.content
                && let Some(offset) = offset_of(other)
            {
                set_offset(other, offset + shift);
            }
        }
        if let Some(offset) = offset_of(&content) {
            set_offset(&mut content, offset + shift);
        }
        let playing = std::mem::replace(&mut self.content, content);
        takes.list[takes.active].content = Some(playing);
        takes.active = index;
        takes.origin = offset_of(&self.content);
        Ok(())
    }

    /// Keep what the clip plays as a take, and go on in a copy of it named
    /// `name`, which plays. Gives the number of the new take, from 0.
    pub(crate) fn new_take(&mut self, first: &str, name: &str) -> usize {
        let shift = self.takes.as_deref().map_or(0.0, |t| self.take_shift(t));
        let current = self.content.clone();
        let origin = offset_of(&self.content);
        let takes = self.takes.get_or_insert_with(|| {
            Arc::new(ClipTakes {
                active: 0,
                origin,
                list: vec![ClipTake { name: first.to_owned(), seed: None, recipe: None, content: None }],
            })
        });
        let takes = Arc::make_mut(takes);
        for take in &mut takes.list {
            if let Some(other) = &mut take.content
                && let Some(offset) = offset_of(other)
            {
                set_offset(other, offset + shift);
            }
        }
        takes.origin = origin;
        takes.list[takes.active].content = Some(current);
        takes.list.push(ClipTake { name: name.to_owned(), seed: None, recipe: None, content: None });
        takes.active = takes.list.len() - 1;
        takes.active
    }

    /// Throw away take `index` (from 0). When it plays, the take before it
    /// plays, or the next one for the first. With one take left, the clip
    /// has no takes.
    pub(crate) fn remove_take(&mut self, index: usize) -> Result<()> {
        let takes = self.takes.as_deref().context("the clip has no other takes")?;
        if index >= takes.list.len() {
            bail!("the clip has {} takes", takes.list.len());
        }
        if index == takes.active {
            self.select_take(if index > 0 { index - 1 } else { 1 })?;
        }
        let Some(takes) = self.takes.as_mut() else { return Ok(()) };
        let takes = Arc::make_mut(takes);
        takes.list.remove(index);
        if index < takes.active {
            takes.active -= 1;
        }
        if takes.list.len() < 2 {
            self.takes = None;
        }
        Ok(())
    }
}

/// The takes of a clip that an older paw kept in `clip.meta.takes`
/// (`{ active, origin, list }`, each entry with `notes` and `controls` or
/// `file`, `offset` and `gain`), as the model keeps them. Takes out the
/// key. Says what it leaves out in `problems`.
pub(crate) fn from_meta(clip: &mut Clip, problems: &mut Vec<String>) {
    let Some(old) = clip.meta.remove("takes") else { return };
    let what = |why: &str| format!("clip {}: the takes in its meta are left out: {why}", clip.name);
    let list = old.get("list").and_then(serde_json::Value::as_array);
    let Some(list) = list.filter(|l| l.len() > 1) else { return };
    let active = old.get("active").and_then(serde_json::Value::as_u64).map_or(0, |a| a.saturating_sub(1));
    let Ok(active) = usize::try_from(active) else { return problems.push(what("no take plays")) };
    if active >= list.len() {
        return problems.push(what("the take that plays is not in the list"));
    }
    let mut takes = Vec::with_capacity(list.len());
    for (i, entry) in list.iter().enumerate() {
        let text = |key: &str| entry.get(key).and_then(serde_json::Value::as_str).map(str::to_owned);
        let content = if i == active {
            None
        } else {
            match old_content(&clip.content, entry) {
                Ok(content) => Some(content),
                Err(err) => return problems.push(what(&format!("take {}: {err:#}", i + 1))),
            }
        };
        takes.push(ClipTake {
            name: text("name").unwrap_or_else(|| format!("{} {}", clip.name, i + 1)),
            seed: entry.get("seed").and_then(serde_json::Value::as_u64),
            recipe: entry.get("recipe").and_then(|r| serde_json::from_value(r.clone()).ok()),
            content,
        });
    }
    let origin = old.get("origin").and_then(serde_json::Value::as_f64).or_else(|| offset_of(&clip.content));
    clip.takes = Some(Arc::new(ClipTakes { active, origin, list: takes }));
}

/// The content of an entry of `meta.takes` of a clip that holds `like`.
fn old_content(like: &ClipContent, entry: &serde_json::Value) -> Result<ClipContent> {
    match like {
        ClipContent::Midi { .. } => {
            let notes: Vec<Note> = serde_json::from_value(entry.get("notes").cloned().unwrap_or_default())
                .context("its notes")?;
            let controls: Vec<Control> =
                serde_json::from_value(entry.get("controls").cloned().unwrap_or_default()).context("its moves")?;
            let mut sorted = notes;
            sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
            let mut notes = Notes::new();
            notes.assign(sorted);
            Ok(ClipContent::Midi { notes, controls })
        }
        ClipContent::Audio { file, offset, gain, .. } => Ok(ClipContent::Audio {
            file: entry.get("file").and_then(serde_json::Value::as_str).map_or_else(|| file.clone(), Into::into),
            offset: entry.get("offset").and_then(serde_json::Value::as_f64).unwrap_or(*offset),
            gain: entry.get("gain").and_then(serde_json::Value::as_f64).unwrap_or(*gain),
            edits: Vec::new(),
        }),
        other => bail!("a {} clip kept no takes in its meta", other.kind()),
    }
}
