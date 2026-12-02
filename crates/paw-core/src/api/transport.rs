//! `paw.api`: the transport, live notes and auditions.

use paw_types::EventKind;

use crate::model::Id;
use crate::session::{PreviewView, TransportPatch, TransportView};

use super::midi::live_velocity;
use super::typed::{Many, Raw};
use super::{LiveAttr, LuaResult, patch};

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
    /// Record on the armed parts.
    fn transport_record(_, sh) -> () { sh.session.borrow_mut().record().lua() }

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
