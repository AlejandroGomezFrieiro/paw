//! `paw.api`: the transport, live notes and auditions.

use paw_types::EventKind;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::model::Id;
use crate::model::nest::Place;
use crate::session::{PreviewView, TakeClip, TransportPatch, TransportView};

use super::midi::live_velocity;
use super::typed::{Data, Many, Raw};
use super::{LiveAttr, LuaResult, patch};

/// What goes wrong in the next take, on the lane of one part
/// (`paw.api.record_faults`).
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordFaults {
    /// The part whose take goes wrong.
    part: Id,
    /// Frames of the take that find the buffer full, as if the disk fell
    /// behind there.
    #[serde(default)]
    full: Option<FrameSpan>,
    /// The writer stops with an error once its file holds this many frames.
    #[serde(default)]
    panic_after: Option<u64>,
    /// The writer does not write the last header of its file.
    #[serde(default)]
    no_final_header: bool,
}

/// Frames of a take, from `from` up to `to`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameSpan {
    from: u64,
    to: u64,
}

impl From<RecordFaults> for crate::session::TakeFaults {
    fn from(faults: RecordFaults) -> Self {
        Self {
            part: faults.part,
            forced_full: faults.full.map(|span| (span.from, span.to)),
            writer: paw_engine::record::WriterFaults { panic_after: faults.panic_after, no_final_header: faults.no_final_header },
        }
    }
}

functions! {
    /// The transport: whether the song plays or records, where, and its
    /// loop.
    fn transport_get(_, sh) -> TransportView { Ok(sh.session.borrow().transport_view()) }
    /// What moves of the transport by itself, as `transport_get` gives it
    /// but without a table, for what is read on each frame: `playing`,
    /// `position`, `counting` and `take` (nil while nothing records).
    fn transport_playhead(_, sh) -> Many<(bool, f64, u32, Option<u32>)> {
        let (playing, position, counting, take) = sh.session.borrow().playhead();
        Ok(Many((playing, position, counting, take)))
    }
    /// Change the transport: a table of the entries to change, as
    /// `transport_get` gives them (`{ loop_enabled = true }`), or one `key` and
    /// its value. Only the key form clears an entry (`nil`).
    /// @type function(patch: types.TransportChanges)
    /// @type function(key: string, value: nil)
    fn transport_set(lua, sh, key: Raw, value: Raw) -> () {
        let patch: TransportPatch = patch(lua, key.0, value.0)?;
        sh.session.borrow_mut().transport_patch(patch).lua()
    }
    /// Play the song from where it is.
    fn transport_play(_, sh) -> () {
        sh.session.borrow_mut().play();
        Ok(())
    }
    /// Stop the song. A take that records ends at once, and its clips
    /// come a moment later, with the event `transport.recorded`.
    fn transport_stop(_, sh) -> () {
        sh.session.borrow_mut().stop();
        Ok(())
    }
    /// Move the song to `beats`.
    fn transport_seek(_, sh, beats: f64) -> () {
        sh.session.borrow_mut().seek(beats);
        Ok(())
    }
    /// Play a note on a part, with a MIDI 2.0 attribute if one is given.
    fn note_on(_, sh, part: Id, pitch: u8, velocity: Option<f64>, attr: LiveAttr) -> () {
        let vel = live_velocity(velocity)?;
        if pitch > 127 {
            return Err(mlua::Error::runtime(format!("a pitch goes up to 127, not {pitch}")));
        }
        sh.session.borrow_mut().live_note(part, pitch, vel, attr.engine()).lua()
    }
    /// Stop a note that `note_on` plays on a part, or with no pitch each
    /// note of the part.
    fn note_off(_, sh, part: Id, pitch: Option<u8>) -> () {
        match pitch {
            Some(key) => sh.session.borrow_mut().live_note_off(part, key).lua(),
            None => sh.session.borrow_mut().live(part, EventKind::AllNotesOff).lua(),
        }
    }
    /// The blocks (a `scope_path`) that the window which starts a record
    /// was entered through. The next takes of a part of a subproject have
    /// the beats of the subproject in these blocks, or else in the block
    /// that plays the part where the take begins. `paw.transport.record`
    /// gives the blocks of the current window. Nothing changes while a take
    /// records.
    fn record_through(_, sh, blocks: Vec<Id>) -> () {
        sh.session.borrow_mut().record_through(blocks);
        Ok(())
    }
    /// Merge the notes of a take into the clips that they were played over,
    /// or make a clip of its own from them: for the takes that record or
    /// close now, and for the takes to come. `paw.opt.midi_record` gives it.
    /// A take that comes back from a safety copy keeps it.
    fn record_merge(_, sh, merge: bool) -> () {
        sh.session.borrow_mut().record_merge(merge);
        Ok(())
    }
    /// The take that a clip was made from: its number, the beats of the
    /// song that it was played over, and its blocks. A piece that a cut of
    /// the clip made has the same. nil for a clip that no
    /// take made, and for the clip of an older take.
    fn take_clip(_, sh, id: Id) -> Option<TakeClip> { Ok(sh.session.borrow().take_clip(id)) }
    /// Keep the clips of a take apart from the clips on the timeline: they
    /// do not become takes of them and do not merge into them. `take` is
    /// the number of a take that records or that stopped and is not clips
    /// yet (`transport_get`), and it is an error for any other. A take that
    /// comes back from a safety copy stays apart too.
    fn take_keep_apart(_, sh, take: u32) -> () { sh.session.borrow_mut().take_keep_apart(take).lua() }
    /// The beat of the song at which the beat `beat` of the part was
    /// played, for a clip that `take_clip` knows. nil for another clip.
    fn take_beat(_, sh, id: Id, beat: f64) -> Option<f64> { Ok(sh.session.borrow().take_beat(id, beat)) }
    /// The blocks that place a part of a subproject in the song at the
    /// beat `beat` of the song, from the song inwards: those of the block
    /// that plays there, or else of the nearest one. While a take records,
    /// the blocks of the take win. Empty for a part of the song.
    fn part_path(_, sh, part: Id, beat: f64) -> Vec<Id> { Ok(sh.session.borrow().place_of(part, beat).path) }
    /// The blocks that play the most of a part of a subproject from its beat
    /// `from` to its beat `to`, from the song inwards: a render of these beats
    /// through them has all that one place can play. Of blocks that play as
    /// much, those of `through` win, and then the first. Empty for a part of
    /// the song, and for a part that no block plays.
    fn part_fullest_path(_, sh, part: Id, from: f64, to: f64, through: Vec<Id>) -> Vec<Id> {
        let session = sh.session.borrow();
        Ok(Place::fullest(&session.doc.project, part, from, to, &through).map_or_else(Vec::new, |place| place.path))
    }
    /// Record on the armed parts.
    fn transport_record(_, sh) -> () { sh.session.borrow_mut().record().lua() }
    /// Make the next take go wrong on one part, as a disk that falls behind
    /// or a writer that fails would, so that a test can check what paw does
    /// then. The faults last for one take.
    fn record_faults(_, sh, faults: Data<RecordFaults>) -> () {
        sh.session.borrow_mut().set_record_faults(faults.0.into());
        Ok(())
    }

    /// `trial_end(false)` discards the edits made after `trial_begin`. The
    /// project is then as it was and the undo history does not change.
    /// `trial_end(true)` keeps the edits as one step.
    fn trial_begin(_, sh) -> () { sh.session.borrow_mut().trial_begin().lua() }
    /// End the trial that `trial_begin` started: keep its edits as the next
    /// undo step, or put the project back as it was. True when a trial was
    /// under way.
    fn trial_end(_, sh, keep: Option<bool>) -> bool { Ok(sh.session.borrow_mut().trial_end(keep.unwrap_or(false))) }
    /// True while a trial is under way.
    fn trial_active(_, sh) -> bool { Ok(sh.session.borrow().trial_active()) }
    /// A sound file heard on its own over everything, outside the project.
    fn preview_play(_, sh, file: String) -> () { sh.session.borrow_mut().preview_play(std::path::Path::new(&file)).lua() }
    /// Stop the sound file that `preview_play` plays.
    fn preview_stop(_, sh) -> () {
        sh.session.borrow_mut().preview_stop();
        Ok(())
    }
    /// The level of the sound file heard on its own, in dB.
    fn preview_level(_, sh, db: f64) -> () {
        sh.session.borrow_mut().preview_set_level(db);
        Ok(())
    }
    /// What is heard on its own, nil when nothing is.
    fn preview_get(_, sh) -> Option<PreviewView> { Ok(sh.session.borrow().preview_view()) }
}
