use std::sync::Arc;

use paw_types::TempoMap;
use serde_json::{Map, Value};

use super::*;
use crate::model::modifiers::{ChainKey, Midi};
use crate::model::{Clip, ClipContent, ClipLane, LaneId, Note, Notes, Part, TakeId, Velocity};

fn note(pitch: u8, start: f64, length: f64) -> Note {
    Note { start, length, pitch, velocity: Velocity(100), meta: Map::new(), lyric: None, id: 0, attr: None }
}

fn clip(id: Id, start: f64, length: f64, notes: Vec<Note>) -> Arc<Clip> {
    let content = ClipContent::Midi { notes: Notes::from(notes), controls: Vec::new() };
    Arc::new(Clip { start, length, ..Clip::new(id, content) })
}

fn triad(root: u8, start: f64) -> Vec<Note> {
    [0, 4, 7].iter().map(|s| note(root + s, start, 4.0)).collect()
}

fn part(id: Id, name: &str, clips: Vec<Arc<Clip>>) -> Arc<Part> {
    let mut part = Part::new(id);
    part.name = name.into();
    for c in clips {
        part.clips.push(c);
    }
    Arc::new(part)
}

/// The song of eight bars: two parts of four one-bar clips.
fn song_parts() -> Vec<Arc<Part>> {
    let low = (0..4).map(|i| clip(10 + i, i as f64 * 4.0, 4.0, triad(48 + 2 * u8::try_from(i).unwrap(), 0.0))).collect();
    let high = (0..4).map(|i| clip(20 + i, 16.0 + i as f64 * 4.0, 4.0, triad(60 + u8::try_from(i).unwrap(), 0.0))).collect();
    vec![part(1, "Keys", low), part(2, "Pad", high)]
}

struct Fixture {
    map: TempoMap,
    index: Harmony,
}

impl Fixture {
    fn new() -> Self {
        Self { map: TempoMap::default(), index: Harmony::default() }
    }

    fn update(&mut self, parts: &[Arc<Part>]) -> &Reading {
        self.update_with(parts, Generations::default(), |_, _| None)
    }

    fn update_with(&mut self, parts: &[Arc<Part>], stacks: Generations, played: impl Fn(&Part, &Clip) -> Option<Played>) -> &Reading {
        let song = Song { parts: parts.iter(), stacks, step: 0.5, tempo: 0, map: &self.map, heard: None };
        self.index.update(&song, played);
        self.index.reading().expect("a reading after an update")
    }
}

/// The reading of `parts` by an index that saw nothing before.
fn whole(parts: &[Arc<Part>]) -> Reading {
    let mut fresh = Fixture::new();
    let r = fresh.update(parts);
    Reading { chords: r.chords.clone(), keys: r.keys.clone() }
}

#[test]
fn an_edit_of_one_clip_reads_that_clip_again_and_gives_the_whole_reading() {
    let mut f = Fixture::new();
    let mut parts = song_parts();
    f.update(&parts);
    let before = f.index.counts();
    let mut keys = (*parts[0]).clone();
    let moved = clip(12, 8.0, 4.0, triad(55, 0.0));
    keys.clips = keys.clips.iter().map(|c| if c.id == 12 { moved.clone() } else { c.clone() }).collect();
    parts[0] = Arc::new(keys);
    let reading = f.update(&parts);
    assert_eq!(*reading, whole(&parts), "the reading after the edit is the reading of the whole song");
    let after = f.index.counts();
    assert_eq!((after.parts - before.parts, after.clips - before.clips, after.readings - before.readings), (1, 1, 1), "one part, one clip, one reading");
}

/// `parts` with the clip `id` of the part at `at` changed by `edit`.
fn with_clip(parts: &[Arc<Part>], at: usize, id: Id, edit: impl FnOnce(&mut Clip)) -> Vec<Arc<Part>> {
    let mut parts = parts.to_vec();
    let mut changed = (*parts[at]).clone();
    let slot = changed.clips.iter().position(|c| c.id == id).expect("the part has the clip");
    let mut clip = (*changed.clips[slot]).clone();
    edit(&mut clip);
    changed.clips[slot] = Arc::new(clip);
    parts[at] = Arc::new(changed);
    parts
}

#[test]
fn a_note_added_changes_only_the_window_that_it_sounds_in() {
    let table = [
        ("a note above the bass: the window takes it into its weights", 74, (0, 0, 1)),
        ("a note under the bass: the window is read again from the 4 notes there", 40, (1, 4, 0)),
    ];
    for (case, pitch, (read, notes_read, weighed)) in table {
        let mut f = Fixture::new();
        let parts = song_parts();
        f.update(&parts);
        let before = f.index.counts();
        let parts = with_clip(&parts, 0, 11, |c| {
            let ClipContent::Midi { notes, .. } = &mut c.content else { unreachable!("a MIDI clip") };
            let mut list: Vec<Note> = notes.iter().cloned().collect();
            list.push(note(pitch, 2.0, 0.5));
            *notes = Notes::from(list);
        });
        let reading = f.update(&parts);
        assert_eq!(*reading, whole(&parts), "{case}");
        let after = f.index.counts();
        let work = (after.windows - before.windows, after.notes - before.notes, after.weighed - before.weighed);
        assert_eq!(work, (read, notes_read, weighed), "{case}");
    }
}

#[test]
fn a_clip_moved_far_and_back_gives_back_the_room_of_its_windows() {
    let mut f = Fixture::new();
    let parts = song_parts();
    f.update(&parts);
    f.update(&with_clip(&parts, 1, 23, |c| c.start = 40_000.0));
    f.update(&parts);
    let room = f.index.song.as_ref().expect("a reading of the song").room();
    assert!(room <= 128, "room for {room} windows, for a song of 64 windows");
}

#[test]
fn each_kind_of_edit_gives_the_reading_of_the_whole_song() {
    let parts = song_parts();
    let loop_on = |c: &mut Clip| (c.looped, c.loop_length, c.length) = (true, Some(1.5), 7.0);
    let mut drums = (*parts[1]).clone();
    drums.name = "Drums".into();
    let table: [(&str, Vec<Arc<Part>>); 4] = [
        ("a loop on, longer than the clip was", with_clip(&parts, 0, 12, loop_on)),
        ("a shorter clip that ends the song inside a window", with_clip(&parts, 1, 23, |c| c.length = 1.25)),
        ("a part that becomes a drum part", vec![parts[0].clone(), Arc::new(drums)]),
        ("a part deleted", vec![parts[1].clone()]),
    ];
    for (edit, edited) in table {
        let mut f = Fixture::new();
        f.update(&parts);
        let reading = f.update(&edited);
        assert_eq!(*reading, whole(&edited), "{edit}");
    }
}

#[test]
fn a_new_signature_reads_the_bars_again() {
    let mut f = Fixture::new();
    let parts = song_parts();
    f.update(&parts);
    f.map = TempoMap::constant(120.0, 3, 4);
    let song = Song { parts: parts.iter(), stacks: Generations::default(), step: 0.5, tempo: 1, map: &f.map, heard: None };
    f.index.update(&song, |_, _| None);
    let mut fresh = Harmony::default();
    fresh.update(&song, |_, _| None);
    assert_eq!(f.index.reading(), fresh.reading());
}

#[test]
fn a_change_that_does_not_change_the_notes_keeps_the_reading() {
    let mut f = Fixture::new();
    let mut parts = song_parts();
    f.update(&parts);
    let (counts, revision) = (f.index.counts(), f.index.revision());
    let mut renamed = (*parts[1]).clone();
    renamed.name = "Strings".into();
    parts[1] = Arc::new(renamed);
    f.update(&parts);
    let after = f.index.counts();
    assert_eq!((after.clips, after.readings), (counts.clips, counts.readings), "no clip and no song read again");
    assert_eq!(f.index.revision(), revision, "the revision stays");
}

#[test]
fn muted_and_drum_parts_and_hidden_notes_do_not_sound() {
    let mut f = Fixture::new();
    let mut muted = (*part(3, "Lead", vec![clip(30, 0.0, 4.0, triad(61, 0.0))])).clone();
    muted.set_mute(true);
    let mut mapped = (*part(5, "Perc two", vec![])).clone();
    mapped.name = "Toms".into();
    mapped.meta.insert("drums".into(), Value::Bool(true));
    mapped.clips.push(clip(50, 0.0, 4.0, triad(62, 0.0)));
    let trimmed = vec![note(60, -1.0, 2.0), note(64, 0.0, 8.0), note(67, 3.0, 2.0), note(71, 4.0, 1.0)];
    let parts = vec![
        Arc::new(muted),
        part(4, "Drum kit", vec![clip(40, 0.0, 4.0, triad(63, 0.0))]),
        Arc::new(mapped),
        part(6, "Keys", vec![clip(60, 8.0, 4.0, trimmed)]),
    ];
    f.update(&parts);
    let notes: Vec<(u8, f64, f64)> = f.index.notes_in(&SongRange::default()).iter().map(|n| (n.pitch, n.start, n.length)).collect();
    assert_eq!(notes, [(64, 8.0, 4.0), (67, 11.0, 1.0)]);
}

#[test]
fn another_step_reads_the_song_again() {
    let mut f = Fixture::new();
    let parts = song_parts();
    f.update(&parts);
    let readings = f.index.counts().readings;
    let song = Song { parts: parts.iter(), stacks: Generations::default(), step: 0.25, tempo: 0, map: &f.map, heard: None };
    assert!(!f.index.is_fresh(&song), "a reading of another step is not fresh");
    f.index.update(&song, |_, _| None);
    assert_eq!(f.index.counts().readings, readings + 1);
}

/// What a clip with a stack plays: `notes`, under one key, provisional or not.
fn stacked(notes: &[Note], provisional: bool) -> impl Fn(&Part, &Clip) -> Option<Played> + '_ {
    move |part, _| {
        (part.name == "Stacked").then(|| Played { key: chain_key(), provisional, notes: notes.to_vec() })
    }
}

fn chain_key() -> ChainKey {
    Midi { notes: Notes::from(Vec::new()), controls: Arc::from(Vec::new()) }.source_key()
}

#[test]
fn a_job_that_ends_changes_a_provisional_reading_under_the_same_key() {
    let mut f = Fixture::new();
    let mut parts = song_parts();
    parts.push(part(3, "Stacked", vec![clip(30, 32.0, 4.0, triad(50, 0.0))]));
    let unprocessed = triad(50, 0.0);
    let processed = triad(57, 0.0);
    let before = f.update_with(&parts, Generations::default(), stacked(&unprocessed, true)).chords.clone();
    let counts = f.index.counts();
    let ended = Generations { finished: 1, restacked: 0 };
    let after = f.update_with(&parts, ended, stacked(&processed, false)).chords.clone();
    assert_ne!(after, before, "the notes of the ended job are read");
    assert_eq!(f.index.counts().parts - counts.parts, 1, "only the part with a provisional result is read again");
    let counts = f.index.counts();
    let again = Generations { finished: 2, restacked: 0 };
    f.update_with(&parts, again, stacked(&unprocessed, false));
    assert_eq!(f.index.counts().parts, counts.parts, "a part with no provisional result stays after another job ends");
}

/// The notes of the song as `(pitch, start, length)`.
fn heard(index: &Harmony) -> Vec<(u8, f64, f64)> {
    index.notes_in(&SongRange::default()).iter().map(|n| (n.pitch, n.start, n.length)).collect()
}

#[test]
fn a_take_that_does_not_play_is_left_out() {
    let mut f = Fixture::new();
    let mut keys = (*part(1, "Keys", vec![])).clone();
    let mut lane = ClipLane::new(LaneId::new(1), TakeId::new(1), "midi".parse().expect("a kind"));
    lane.takes.push(crate::model::Take { id: TakeId::new(2), name: "second".into() });
    keys.add_clip_lane(lane);
    for (id, take, pitch) in [(10, 1, 60), (11, 2, 72)] {
        let mut on_take = (*clip(id, 0.0, 4.0, vec![note(pitch, 0.0, 4.0)])).clone();
        on_take.take = Some(TakeId::new(take));
        keys.clips.push(Arc::new(on_take));
    }
    f.update(&[Arc::new(keys)]);
    assert_eq!(heard(&f.index), [(60, 0.0, 4.0)]);
}

#[test]
fn a_looped_clip_plays_its_notes_in_each_repeat_and_stops_at_its_end() {
    let mut f = Fixture::new();
    let mut looped = (*clip(10, 8.0, 10.0, vec![note(60, 0.0, 1.0), note(64, 2.0, 1.0), note(67, 5.0, 1.0)])).clone();
    (looped.looped, looped.loop_length) = (true, Some(4.0));
    f.update(&[part(1, "Keys", vec![Arc::new(looped)])]);
    assert_eq!(heard(&f.index), [(60, 8.0, 1.0), (64, 10.0, 1.0), (60, 12.0, 1.0), (64, 14.0, 1.0), (60, 16.0, 1.0)]);
}

#[test]
fn a_solo_leaves_only_the_parts_it_keeps_audible() {
    let mut f = Fixture::new();
    let parts = song_parts();
    let heard_ids: FxHashSet<Id> = [2].into_iter().collect();
    let song = Song { parts: parts.iter(), stacks: Generations::default(), step: 0.5, tempo: 0, map: &f.map, heard: Some(heard_ids) };
    f.index.update(&song, |_, _| None);
    assert!(f.index.notes_in(&SongRange::default()).iter().all(|n| n.part == 2), "only part 2 sounds");
    let all = Song { parts: parts.iter(), stacks: Generations::default(), step: 0.5, tempo: 0, map: &f.map, heard: None };
    assert!(!f.index.is_fresh(&all), "ending the solo is a change");
    f.index.update(&all, |_, _| None);
    assert!(f.index.notes_in(&SongRange::default()).iter().any(|n| n.part == 1), "part 1 sounds again");
}

#[test]
fn a_range_gives_the_notes_that_sound_in_it() {
    let mut f = Fixture::new();
    f.update(&song_parts());
    let range = SongRange { from: Some(4.0), to: Some(8.0), low: Some(50), high: Some(52), except: Some(12) };
    let got: Vec<(u8, Id)> = f.index.notes_in(&range).iter().map(|n| (n.pitch, n.clip)).collect();
    assert_eq!(got, [(52, 10), (50, 11)], "a note that ends where the range starts is in it");
}

#[test]
fn a_long_note_in_a_short_loop_is_cut_at_the_end_of_each_repeat() {
    let mut f = Fixture::new();
    let mut looped = (*clip(10, 0.0, 4.0, vec![note(60, 0.0, 4.0)])).clone();
    (looped.looped, looped.loop_length) = (true, Some(1.0));
    f.update(&[part(1, "Keys", vec![Arc::new(looped)])]);
    assert_eq!(heard(&f.index), [(60, 0.0, 1.0), (60, 1.0, 1.0), (60, 2.0, 1.0), (60, 3.0, 1.0)]);
}

#[test]
fn a_tiny_loop_in_a_long_clip_gives_a_bounded_number_of_notes() {
    let mut f = Fixture::new();
    let mut looped = (*clip(10, 0.0, 1_000_000.0, vec![note(60, 0.0, 0.001)])).clone();
    (looped.looped, looped.loop_length) = (true, Some(0.001));
    f.update(&[part(1, "Keys", vec![Arc::new(looped)])]);
    assert_eq!(heard(&f.index).len(), MAX_REPEATS, "the repeats past the bound are not read");
}

#[test]
fn a_range_with_a_bound_that_is_not_a_number_or_not_in_order_is_refused() {
    let table = [
        (SongRange { from: Some(f64::NAN), ..SongRange::default() }, "harmony_notes: `from` of the range is a finite number of beats, not NaN"),
        (SongRange { to: Some(f64::INFINITY), ..SongRange::default() }, "harmony_notes: `to` of the range is a finite number of beats, not inf"),
        (SongRange { from: Some(8.0), to: Some(4.0), ..SongRange::default() }, "harmony_notes: the range starts at 8, after its end at 4"),
        (SongRange { low: Some(72), high: Some(60), ..SongRange::default() }, "harmony_notes: the lowest pitch of the range, 72, is above its highest, 60"),
    ];
    for (range, message) in table {
        let Err(error) = range.check("harmony_notes") else { panic!("{range:?} was taken") };
        assert_eq!(error.to_string(), message);
    }
    assert!(SongRange { from: Some(4.0), to: Some(4.0), low: Some(60), high: Some(60), except: None }.check("harmony_notes").is_ok());
}
