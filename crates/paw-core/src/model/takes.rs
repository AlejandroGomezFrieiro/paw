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

use super::provenance::Provenance;
use super::{Clip, ClipContent, Control, Note, Notes};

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
    /// How a producer made the take: a derived take, which is kept and not
    /// edited. `None` for a take that was recorded or made by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) provenance: Option<Provenance>,
    /// The provenance of the derived take that a render made this source
    /// take from (ADR 0025). The take is edited as any source take; the
    /// record says where it came from. `None` for a take that no render
    /// made, and always `None` when `provenance` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rendered: Option<Provenance>,
    /// What the take plays, as the clip would hold it. `None` only for the
    /// take that plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ClipContent>,
}

/// A take as `paw.api.clip_get` gives it: no content.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "TakeEntry")]
pub(crate) struct TakeView<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<&'a Provenance>,
    /// The provenance of the derived take that a render made this source
    /// take from.
    #[serde(skip_serializing_if = "Option::is_none")]
    rendered: Option<&'a Provenance>,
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
                .map(|t| TakeView { name: &t.name, provenance: t.provenance.as_ref(), rendered: t.rendered.as_ref() })
                .collect(),
        }
    }

    /// Refuse takes that break the rules of the module: fewer than two
    /// (one is enough when it keeps a provenance), an active take out of the
    /// list or with content, another take with no content or with content
    /// of another kind than `kind`, a take with two provenances.
    pub(crate) fn check(&self, kind: &str) -> Result<()> {
        if self.list.len() < 2 && !self.keeps_provenance() {
            bail!("a clip with takes has two or more");
        }
        if self.list.iter().any(|t| t.provenance.is_some() && t.rendered.is_some()) {
            bail!("a take is derived or rendered, not both");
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

    /// Whether a take keeps a provenance: a clip whose one take a producer
    /// or a render made keeps it as a list of one take.
    pub(crate) fn keeps_provenance(&self) -> bool {
        self.list.iter().any(|t| t.provenance.is_some() || t.rendered.is_some())
    }

    /// The takes of the piece of a clip from beat `from` to `to` of the
    /// clip: what a cut gives each side. For notes, each take keeps those
    /// that start in the piece, counted from its start and each whole, and
    /// the moves of those notes (by the owner rule of `model::owners`) and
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
    /// What the clip plays, then what each other take holds: each content
    /// that the clip keeps, for the readers that must see all of them (the
    /// nests that a song holds, the files that it uses).
    pub(crate) fn contents(&self) -> impl Iterator<Item = &ClipContent> {
        let takes = self.takes.as_deref().into_iter().flat_map(|t| &t.list);
        std::iter::once(&self.content).chain(takes.filter_map(|t| t.content.as_ref()))
    }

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
                list: vec![ClipTake { name: first.to_owned(), provenance: None, rendered: None, content: None }],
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
        takes.list.push(ClipTake { name: name.to_owned(), provenance: None, rendered: None, content: None });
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
        if takes.list.len() == 1 {
            bail!("the only take of a derived lane: use :lane.detach");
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
        if takes.list.len() < 2 && !takes.keeps_provenance() {
            self.takes = None;
        }
        Ok(())
    }
}

/// The takes of a clip that an older paw kept in `clip.meta.takes`
/// (`{ active, origin, list }`, each entry with `notes` and `controls` or
/// `file`, `offset` and `gain`), as the model keeps them. Takes out the
/// key. Says what it leaves out in `problems`: the takes that it cannot
/// read, and the recipe of a derived take, which has no hash of its source.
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
        let name = text("name").unwrap_or_else(|| format!("{} {}", clip.name, i + 1));
        if entry.get("recipe").is_some() {
            problems.push(old_recipe(&clip.name, &name));
        }
        takes.push(ClipTake { name, provenance: None, rendered: None, content });
    }
    let origin = old.get("origin").and_then(serde_json::Value::as_f64).or_else(|| offset_of(&clip.content));
    clip.takes = Some(Arc::new(ClipTakes { active, origin, list: takes }));
}

/// The line of `problems` for the recipe of an older paw on take `take` of
/// clip `clip`: it is left out, and the take is a source take now.
pub(crate) fn old_recipe(clip: &str, take: &str) -> String {
    format!("clip {clip}: take {take} keeps the recipe of an older paw, which is left out: it is a source take now")
}

/// The content of an entry of `meta.takes` of a clip that holds `like`.
fn old_content(like: &ClipContent, entry: &serde_json::Value) -> Result<ClipContent> {
    match like {
        ClipContent::Midi { .. } => {
            let list = |key: &str| entry.get(key).cloned().unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
            let notes: Vec<Note> = serde_json::from_value(list("notes")).context("its notes")?;
            let controls: Vec<Control> = serde_json::from_value(list("controls")).context("its moves")?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ControlKind, Velocity};

    fn note(pitch: u8, start: f64, length: f64) -> Note {
        Note { start, length, pitch, velocity: Velocity(100), meta: Default::default(), lyric: None, id: 0, attr: None }
    }

    fn midi(notes: &[(u8, f64, f64)]) -> ClipContent {
        let mut list = Notes::new();
        list.assign(notes.iter().map(|&(p, s, l)| note(p, s, l)).collect());
        ClipContent::Midi { notes: list, controls: Vec::new() }
    }

    fn audio(file: &str, offset: f64) -> ClipContent {
        ClipContent::Audio { file: file.into(), offset, gain: 0.0, edits: Vec::new() }
    }

    fn pitches(content: &ClipContent) -> Vec<(u8, f64)> {
        match content {
            ClipContent::Midi { notes, .. } => notes.iter().map(|n| (n.pitch, n.start)).collect(),
            other => panic!("a {} clip", other.kind()),
        }
    }

    fn offset(content: &ClipContent) -> f64 {
        offset_of(content).expect("an offset")
    }

    /// A MIDI clip of 4 beats with two takes: take 1 (60 at 0, 62 at 2) and
    /// take 2, which plays (72 at 1).
    fn two_takes() -> Clip {
        let mut clip = Clip::new(1, midi(&[(60, 0.0, 1.0), (62, 2.0, 1.0)]));
        clip.name = "lead".into();
        clip.length = 4.0;
        clip.new_take("take 1", "take 2");
        clip.content = midi(&[(72, 1.0, 1.0)]);
        clip
    }

    #[test]
    fn a_new_take_keeps_what_played_and_plays_a_copy() {
        let clip = two_takes();
        let takes = clip.takes.as_deref().unwrap();
        assert_eq!((takes.active, takes.list.len()), (1, 2), "the second of two takes plays");
        assert_eq!(pitches(&clip.take_content(0).unwrap()), [(60, 0.0), (62, 2.0)], "take 1 keeps its notes");
        takes.check("midi").unwrap();
    }

    #[test]
    fn a_step_to_another_take_swaps_the_contents_and_back() {
        let mut clip = two_takes();
        clip.select_take(0).unwrap();
        assert_eq!(pitches(&clip.content), [(60, 0.0), (62, 2.0)], "take 1 plays");
        assert_eq!(pitches(&clip.take_content(1).unwrap()), [(72, 1.0)], "take 2 is kept");
        clip.select_take(1).unwrap();
        assert_eq!(pitches(&clip.content), [(72, 1.0)], "take 2 plays again");
        clip.takes.as_deref().unwrap().check("midi").unwrap();
    }

    #[test]
    fn a_trim_of_a_sound_clip_moves_the_offsets_of_its_other_takes() {
        let mut clip = Clip::new(1, audio("a.wav", 0.0));
        clip.new_take("take 1", "take 2");
        clip.content = audio("b.wav", 2.0);
        Arc::make_mut(clip.takes.as_mut().unwrap()).origin = Some(2.0);
        if let ClipContent::Audio { offset, .. } = &mut clip.content {
            *offset = 2.5;
        }
        assert_eq!(offset(&clip.take_content(0).unwrap()), 0.5, "take 1 moves as far as the trim");
        clip.select_take(0).unwrap();
        assert_eq!(offset(&clip.content), 0.5, "and plays from there");
        assert_eq!(offset(&clip.take_content(1).unwrap()), 2.5, "take 2 keeps where the trim left it");
    }

    #[test]
    fn a_removed_take_that_plays_gives_way_to_the_one_before() {
        let mut clip = two_takes();
        clip.new_take("take 1", "take 3");
        clip.remove_take(2).unwrap();
        assert_eq!(clip.takes.as_deref().unwrap().active, 1, "take 2 plays");
        clip.remove_take(0).unwrap();
        assert!(clip.takes.is_none(), "one take left is a clip with no takes");
        assert_eq!(pitches(&clip.content), [(72, 1.0)], "which plays take 2");
    }

    #[test]
    fn each_piece_of_a_cut_keeps_whole_the_notes_that_start_in_it() {
        let mut clip = two_takes();
        clip.content = midi(&[(72, 1.0, 1.0)]);
        if let Some(ClipContent::Midi { controls, .. }) = &mut Arc::make_mut(clip.takes.as_mut().unwrap()).list[0].content {
            *controls = vec![Control { start: 2.5, what: ControlKind::Pressure, value: 0.5, key: Some(62) }];
        }
        let takes = clip.takes.as_deref().unwrap();
        let left = takes.piece(0.0, 2.0, None);
        let right = takes.piece(2.0, 4.0, None);
        let content = |t: &ClipTakes| t.list[0].content.clone().unwrap();
        assert_eq!(pitches(&content(&left)), [(60, 0.0)], "the left piece keeps the note at 0");
        assert_eq!(pitches(&content(&right)), [(62, 0.0)], "the right piece the note at 2, from its start");
        let moves = |t: &ClipTakes| match content(t) {
            ClipContent::Midi { controls, .. } => controls.iter().map(|c| c.start).collect::<Vec<_>>(),
            _ => unreachable!(),
        };
        assert_eq!((moves(&left), moves(&right)), (vec![], vec![0.5]), "the move goes with its note");
    }

    #[test]
    fn a_join_of_two_pieces_gives_the_takes_of_the_whole() {
        let clip = two_takes();
        let takes = clip.takes.as_deref().unwrap();
        let mut left = takes.piece(0.0, 2.0, None);
        left.join(&takes.piece(2.0, 4.0, None), 2.0).unwrap();
        assert_eq!(pitches(left.list[0].content.as_ref().unwrap()), [(60, 0.0), (62, 2.0)], "take 1 is whole again");
    }

    #[test]
    fn the_takes_of_an_old_meta_become_takes_of_the_clip() {
        let mut clip = Clip::new(1, midi(&[(72, 0.0, 1.0)]));
        clip.name = "lead".into();
        clip.meta.insert(
            "takes".into(),
            serde_json::json!({ "active": 2, "list": [
                { "name": "take 1", "notes": [{ "start": 1.0, "length": 1.0, "pitch": 60, "velocity": 90 }] },
                { "name": "take 2" }
            ] }),
        );
        let mut problems = Vec::new();
        from_meta(&mut clip, &mut problems);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!clip.meta.contains_key("takes"), "the meta keeps no takes");
        assert_eq!(pitches(&clip.take_content(0).unwrap()), [(60, 1.0)], "take 1 has its notes");
        clip.takes.as_deref().unwrap().check("midi").unwrap();
    }

    #[test]
    fn old_takes_that_cannot_be_read_are_left_out_and_said() {
        let mut clip = Clip::new(1, midi(&[]));
        clip.name = "lead".into();
        clip.meta.insert("takes".into(), serde_json::json!({ "active": 1, "list": [{}, { "notes": "none" }] }));
        let mut problems = Vec::new();
        from_meta(&mut clip, &mut problems);
        assert!(clip.takes.is_none(), "no takes");
        assert_eq!(problems.len(), 1, "one problem: {problems:?}");
        assert!(problems[0].starts_with("clip lead: the takes in its meta are left out: take 2"), "{}", problems[0]);
    }
}
