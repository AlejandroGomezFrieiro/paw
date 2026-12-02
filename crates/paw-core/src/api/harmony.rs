//! `paw.api`: the chord reading of the song, which `paw.harmony` gives.

use crate::model::Id;
use crate::session::harmony::{Chord, ChordOptions, ChordTime, Key, QUALITIES, Quality, ReadingView, SongNote, SongRange, Tone, check_step};

use super::LuaResult;
use super::typed::Data;

functions! {
    // --- harmony ---
    /// The built-in chord reading of the song, in windows of `step` beats:
    /// the chords that sound from `from` to `to` (all of them when not
    /// given), the keys, and a revision that changes with the reading. A
    /// step is at least 1/64 of a beat, and a reading reads at most about a
    /// million windows.
    fn harmony_reading(_, sh, step: f64, from: Option<f64>, to: Option<f64>) -> ReadingView {
        let step = check_step("harmony_reading", step).lua()?;
        Ok(sh.session.borrow_mut().harmony_reading(step, from, to))
    }
    /// Bring the reading in windows of `step` beats up to date, and give
    /// its revision: a number that changes each time the reading changes.
    fn harmony_revision(_, sh, step: f64) -> u64 {
        let step = check_step("harmony_revision", step).lua()?;
        Ok(sh.session.borrow_mut().harmony_revision(step))
    }
    /// True when the reading in windows of `step` beats agrees with the
    /// notes, so that `harmony_reading` answers at once.
    fn harmony_fresh(_, sh, step: f64) -> bool {
        let step = check_step("harmony_fresh", step).lua()?;
        Ok(sh.session.borrow().harmony_fresh(step))
    }
    /// Forget the reading: the next one reads all the notes again.
    fn harmony_reset(_, sh) -> () {
        sh.session.borrow_mut().harmony_reset();
        Ok(())
    }
    /// The notes that the pitched parts of the song play in `range` (all of
    /// them when not given), in beats of the song, with their part and clip.
    /// The bounds of `range` are finite and in order.
    fn harmony_notes(_, sh, step: f64, range: Option<Data<SongRange>>) -> Vec<SongNote> {
        let step = check_step("harmony_notes", step).lua()?;
        let range = range.map(|r| r.0).unwrap_or_default();
        range.check("harmony_notes").lua()?;
        Ok(sh.session.borrow_mut().harmony_notes(step, &range))
    }
    /// True when the chord reading leaves a part out: a drum part.
    fn harmony_is_drums(_, sh, part: Id) -> bool { sh.session.borrow().harmony_is_drums(part).lua() }
    /// The chord qualities that the reading knows, in its order.
    fn harmony_qualities(_, _) -> Vec<&'static Quality> { Ok(QUALITIES.iter().collect()) }
    /// The chords of a list of notes in beats.
    fn harmony_chords_of(_, _, notes: Data<Vec<Tone>>, opts: Option<Data<ChordOptions>>) -> Vec<Chord> {
        let opts = opts.map(|o| o.0).unwrap_or_default();
        opts.step.map(|step| check_step("harmony_chords_of", step)).transpose().lua()?;
        Ok(crate::session::harmony::chords(&notes.0, &opts))
    }
    /// The keys of a list of notes, bar by bar: `bars` holds the start of
    /// each bar, then the end of the last.
    fn harmony_keys_of(_, _, notes: Data<Vec<Tone>>, bars: Vec<f64>, chords: Option<Data<Vec<ChordTime>>>) -> Vec<Key> {
        Ok(crate::session::harmony::keys(&notes.0, &bars, &chords.map(|c| c.0).unwrap_or_default()))
    }
}
