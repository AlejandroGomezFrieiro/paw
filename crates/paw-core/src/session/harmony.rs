//! The chord reading of the song for `paw.harmony`: which chords and keys
//! sound, read from the notes that the pitched parts play. The index
//! (`harmony/index.rs`) keeps the reading, and the reading itself is in
//! `harmony/read.rs`. This file gives the index the song: the parts, the
//! tempo map, and what each clip plays through its stacks.

mod index;
mod read;

pub(crate) use index::is_drums;

use std::borrow::Cow;
use std::sync::Arc;

use anyhow::{Context, Result};

pub(crate) use index::{Harmony, SongNote, SongRange};
pub(crate) use read::{Chord, ChordOptions, ChordTime, Key, QUALITIES, Quality, Tone, check_step, chords, keys};

use super::Session;
use crate::model::modifiers::Modifier;
use crate::model::graph::Routes;
use crate::model::{ClipContent, Id, Part, Project};
use rustc_hash::FxHashSet;
use crate::sync::Results;

/// The built-in reading as `paw.harmony` asks for it.
#[derive(Debug, Default, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyReading")]
pub(crate) struct ReadingView {
    /// The chords that sound in the stretch that was asked for, in order.
    pub chords: Vec<Chord>,
    /// The keys over the whole song, in order.
    pub keys: Vec<Key>,
    /// A number that changes each time the reading changes.
    pub revision: u64,
}

/// The song of `project` as the index reads it, in windows of `step` beats.
fn song_of<'a>(
    project: &'a Project,
    results: &Results,
    step: f64,
) -> index::Song<'a, impl Iterator<Item = &'a Arc<Part>> + Clone> {
    index::Song {
        parts: project.place_parts(None),
        stacks: results.generations(),
        step,
        tempo: project.tempo_stamp(),
        map: project.tempo_map(),
        heard: heard_parts(project),
    }
}

/// The parts that a solo leaves audible: each soloed part, and each part
/// whose output leads to one. `None` when no part is soloed. A send does
/// not carry a solo here.
fn heard_parts(project: &Project) -> Option<FxHashSet<Id>> {
    let soloed: Vec<Id> = project.place_parts(None).filter(|part| part.solo()).map(|part| part.id()).collect();
    if soloed.is_empty() {
        return None;
    }
    let routes = Routes::of(project);
    let mut heard: FxHashSet<Id> = soloed.iter().copied().collect();
    for part in project.place_parts(None) {
        let mut at = part.id();
        for _ in 0..project.parts.len() {
            if heard.contains(&at) {
                heard.insert(part.id());
                break;
            }
            match project.output_with(&routes, at) {
                Some(next) => at = next,
                None => break,
            }
        }
    }
    Some(heard)
}

impl Session {
    /// True when the reading agrees with the song, so that a reading of it
    /// does no work. `step` is the length of a window in beats.
    pub(crate) fn harmony_fresh(&self, step: f64) -> bool {
        self.harmony.is_fresh(&song_of(&self.doc.project, self.engine.mirror.map.stacks(), step))
    }

    /// Bring the reading up to date with the song.
    pub(crate) fn harmony_update(&mut self, step: f64) {
        let Self { doc, engine, harmony, .. } = self;
        let results = engine.mirror.map.stacks();
        let song = song_of(&doc.project, results, step);
        let kinds = &doc.kinds.modifiers;
        harmony.update(&song, |part, clip| {
            let lane = part.lane_stack(clip);
            if !clip.stack.changes() && !lane.changes() {
                return None;
            }
            let Some(ClipContent::Midi { notes, controls }) = clip.playable() else { return None };
            let entries: Cow<'_, [Modifier]> = if lane.is_empty() {
                Cow::Borrowed(&clip.stack.0)
            } else {
                Cow::Owned([clip.stack.0.as_slice(), &lane.0].concat())
            };
            let source = crate::model::modifiers::Midi { notes: notes.clone(), controls: controls.as_slice().into() };
            let reading = results.read(kinds, &entries, entries.len(), source);
            Some(index::Played {
                key: reading.key,
                provisional: reading.provisional,
                notes: reading.result.notes.iter().cloned().collect(),
            })
        });
    }

    /// The chords that sound from `from` to `to` (beats of the song; all of
    /// them when not given) and the keys of the song.
    pub(crate) fn harmony_reading(&mut self, step: f64, from: Option<f64>, to: Option<f64>) -> ReadingView {
        self.harmony_update(step);
        let revision = self.harmony.revision();
        let Some(reading) = self.harmony.reading() else { return ReadingView { revision, ..ReadingView::default() } };
        let sounds = |c: &&Chord| to.is_none_or(|to| c.at < to) && from.is_none_or(|from| c.at + c.length > from);
        ReadingView { chords: reading.chords.iter().filter(sounds).cloned().collect(), keys: reading.keys.clone(), revision }
    }

    /// The revision of the reading once it is up to date.
    pub(crate) fn harmony_revision(&mut self, step: f64) -> u64 {
        self.harmony_update(step);
        self.harmony.revision()
    }

    /// Each note of `range` that sounds in the song, with its part and clip.
    pub(crate) fn harmony_notes(&mut self, step: f64, range: &SongRange) -> Vec<SongNote> {
        self.harmony_update(step);
        self.harmony.notes_in(range)
    }

    /// True when the reading leaves the part `id` out: a drum part.
    pub(crate) fn harmony_is_drums(&self, id: Id) -> Result<bool> {
        let part = self.doc.project.part(id).with_context(|| format!("no part {id}"))?;
        Ok(index::is_drums(part))
    }

    /// Forget the reading: the next one reads the whole song.
    pub(crate) fn harmony_reset(&mut self) {
        self.harmony.reset();
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod revision {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};
    use serde_json::json;

    use super::*;
    use crate::model::Note;
    use crate::session::document::PartOpts;
    use crate::session::{ClipOpts, PartChange};

    const STEP: f64 = 1.0;

    fn note(start: f64, pitch: u8) -> Note {
        serde_json::from_value(json!({ "start": start, "length": 1.0, "pitch": pitch, "velocity": 100 })).unwrap()
    }

    struct Song {
        session: Session,
        bass: (Id, Id),
        lead: (Id, Id),
    }

    fn part_with(session: &mut Session, notes: &[Note]) -> (Id, Id) {
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let opts: ClipOpts = serde_json::from_value(json!({ "name": "riff", "length": 4.0, "notes": notes })).unwrap();
        (part, session.doc.clip_add(part, opts, None, |_| Ok(0.0)).unwrap())
    }

    fn song() -> Song {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let mut session = Session::new(&backend, Registry::with_builtins()).unwrap();
        let bass = part_with(&mut session, &[note(0.0, 36), note(2.0, 43)]);
        let lead = part_with(&mut session, &[note(0.0, 60), note(1.0, 64), note(2.0, 67), note(3.0, 71)]);
        session.flush();
        session.checkpoint();
        Song { session, bass, lead }
    }

    type Edit = fn(&mut Song) -> f64;

    fn set_notes(song: &mut Song, clip: Id, notes: &[Note]) {
        song.session.doc.clip_set_notes(clip, notes.to_vec(), false).unwrap();
    }

    fn mute(song: &mut Song, part: Id, on: bool) {
        song.session.doc.part_set(part, PartChange::Mute(on)).unwrap();
    }

    const EDITS: [(&str, Edit, bool); 8] = [
        ("a note moves in one part", |s| { set_notes(s, s.lead.1, &[note(0.0, 61), note(1.0, 64), note(2.0, 67), note(3.0, 71)]); STEP }, true),
        ("a note is added to another part", |s| { set_notes(s, s.bass.1, &[note(0.0, 36), note(2.0, 43), note(3.0, 30)]); STEP }, true),
        ("a part is muted", |s| { mute(s, s.bass.0, true); STEP }, true),
        ("the step changes", |_| 4.0, true),
        ("the same notes are set again", |s| { set_notes(s, s.lead.1, &[note(0.0, 60), note(1.0, 64), note(2.0, 67), note(3.0, 71)]); STEP }, false),
        ("a part is renamed", |s| { s.session.doc.part_set(s.lead.0, PartChange::Name("lead".into())).unwrap(); STEP }, false),
        ("a part is muted and unmuted in one step", |s| { mute(s, s.lead.0, true); mute(s, s.lead.0, false); STEP }, false),
        ("nothing changes", |_| STEP, false),
    ];

    #[test]
    fn the_revision_changes_with_the_chord_reading_and_only_then() {
        for (name, edit, changes) in EDITS {
            let mut song = song();
            let before = song.session.harmony_revision(STEP);
            assert_eq!(song.session.harmony_revision(STEP), before, "{name}: asking twice");
            let step = edit(&mut song);
            song.session.flush();
            let after = song.session.harmony_revision(step);
            assert_eq!(after != before, changes, "{name}: revision {before} then {after}");
            assert_eq!(song.session.harmony_revision(step), after, "{name}: asking again");
        }
    }

    #[test]
    fn an_undo_and_a_redo_change_the_revision_like_the_edit() {
        let mut song = song();
        let first = song.session.harmony_revision(STEP);
        let bass = song.bass.0;
        mute(&mut song, bass, true);
        song.session.flush();
        song.session.checkpoint();
        let edited = song.session.harmony_revision(STEP);
        assert_ne!(edited, first);
        assert!(song.session.undo());
        song.session.flush();
        let undone = song.session.harmony_revision(STEP);
        assert_ne!(undone, edited, "the notes of the part sound again");
        assert!(song.session.redo());
        song.session.flush();
        assert_ne!(song.session.harmony_revision(STEP), undone, "the part is silent again");
    }
}
