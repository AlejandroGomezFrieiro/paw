//! What the clips of a part play in a span: the notes and the recordings
//! that the engine got, so loops, takes, nests and modifiers are as they
//! play. The engine gets only the file of a frozen part: its score is made
//! of the notes that it has in the project
//! ([`crate::sync::Mirror::frozen_notes`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use paw_engine::device::AskedNote;
use paw_engine::{AudioRegion, ClipSet, MidiEv};
use paw_types::{Attr, Ctl, EventKind, TempoMap};

use super::unheard::SILENT_DB;

/// The time of a span: seconds are from its start, and beats of the song.
pub(super) struct Timing<'a> {
    pub(super) tempo: &'a TempoMap,
    /// The beats that the span starts and ends at, without its tail.
    pub(super) beats: (f64, f64),
    /// The length of the span with its tail, in seconds.
    pub(super) seconds: f64,
    /// The seconds that a part can sound before its notes: the engine
    /// plays each part early by the latency of the mix after it.
    pub(super) early: f64,
}

impl Timing<'_> {
    pub(super) fn seconds_at(&self, beat: f64) -> f64 {
        self.tempo.seconds_between(self.beats.0, beat)
    }

    pub(super) fn beat_at(&self, seconds: f64) -> f64 {
        self.tempo.beat(self.tempo.seconds(self.beats.0) + seconds)
    }

    /// Whether a bar with none of the two lies between a stretch that ends
    /// at beat `to` and one that starts at beat `from`.
    pub(super) fn bar_between(&self, to: f64, from: f64) -> bool {
        self.tempo.bar_of(from) > self.tempo.bar_of(to - 1e-6) + 1
    }
}

/// A note as the span played it.
pub(super) struct Note {
    pub(super) key: u8,
    channel: u8,
    attr: Attr,
    /// In beats of the song, inside the span.
    pub(super) from: f64,
    pub(super) to: f64,
    /// When it is struck and let go, in seconds of the span.
    pub(super) struck: f64,
    pub(super) released: f64,
    pub(super) velocity: f32,
    /// How far its velocity and the volume controllers put it under a full
    /// note, in dB: where it starts, and where it is loudest.
    pub(super) first_db: f64,
    pub(super) loudest_db: f64,
    /// It began before the span: the engine strikes it again at the start.
    pub(super) held_over: bool,
}

/// How far a note of this velocity is under a full note, in dB.
pub(super) fn velocity_db(velocity: f32) -> f64 {
    40.0 * f64::from(velocity).log10()
}

/// What the clips of a part play in a span.
pub(super) struct Score {
    /// In the order that the instrument gets them.
    pub(super) notes: Vec<Note>,
    /// The clips with a note or a recording in the span.
    pub(super) clips: usize,
    /// A recording has sound over [`SILENT_DB`] in the span.
    pub(super) recording: bool,
    volumes: Volumes,
}

impl Score {
    /// What `clips` play in the time of `timing`. The recordings are read
    /// only with `listen`.
    pub(super) fn of(clips: &ClipSet, timing: &Timing<'_>, listen: bool) -> Self {
        let reading = Reading { switches: switch_keys(clips), volumes: Volumes::of(clips), timing };
        let mut notes = reading.notes_of(clips.midi.iter().copied());
        let mut regions: Vec<&AudioRegion> = clips.audio.iter().filter(|region| in_span(region, timing)).collect();
        let mut playing = BTreeSet::new();
        let listed = !notes.is_empty() || !regions.is_empty();
        for piece in clips.all_pieces() {
            let of_piece = reading.notes_of(piece.events());
            let before = regions.len();
            regions.extend(piece.audio().iter().filter(|region| in_span(region, timing)));
            if !of_piece.is_empty() || regions.len() > before {
                playing.insert(piece.id);
            }
            notes.extend(of_piece);
        }
        notes.sort_by(|a, b| a.struck.total_cmp(&b.struck));
        let recording = listen && regions.iter().any(|region| sounds(region, timing));
        Self { notes, clips: playing.len() + usize::from(listed), recording, volumes: reading.volumes }
    }

    /// Whether `note` is under a full note by `headroom` dB or more up to
    /// beat `to`, and can still give a sound. A volume controller at 0 for
    /// all of that time gives none.
    pub(super) fn is_soft_up_to(&self, note: &Note, to: f64, headroom: f64) -> bool {
        let loudest = velocity_db(note.velocity) + self.volumes.db(note.channel, note.from, to.min(note.to)).1;
        loudest.is_finite() && loudest <= -headroom
    }

    /// The notes as an instrument is asked about them.
    pub(super) fn asked(&self) -> Vec<AskedNote> {
        let asked = |note: &Note| AskedNote {
            key: note.key,
            velocity: note.velocity,
            channel: note.channel,
            attribute: (!note.attr.is_none()).then_some((note.attr.kind, note.attr.data)),
        };
        self.notes.iter().map(asked).collect()
    }
}

/// A key on a channel.
type Key = (u8, u8);

/// The keys that the attribute map of the part strikes or holds as
/// keyswitches: they make no sound, also when a note of the part has one.
fn switch_keys(clips: &ClipSet) -> HashSet<Key> {
    let key_of = |kind: &EventKind| match *kind {
        EventKind::NoteOn { key, ch, .. } => Some((key, ch)),
        _ => None,
    };
    clips.switches.events.iter().filter_map(key_of).collect()
}

/// The controllers that instruments take for their volume: the wheel, the
/// breath, the volume and the expression.
const VOLUMES: [u8; 4] = [1, 2, 7, 11];

/// The values of the volume controllers that a part plays, each with its
/// beat, by channel and in order.
struct Volumes(HashMap<Key, Vec<(f64, f64)>>);

impl Volumes {
    fn of(clips: &ClipSet) -> Self {
        let mut values: HashMap<Key, Vec<(f64, f64)>> = HashMap::new();
        for ev in clips.midi.iter().copied().chain(clips.all_pieces().iter().flat_map(|piece| piece.events())) {
            if let EventKind::Control { ctl: Ctl::Cc(number), value, ch } = ev.kind
                && VOLUMES.contains(&number)
            {
                values.entry((number, ch)).or_default().push((ev.beat, value));
            }
        }
        for points in values.values_mut() {
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        Self(values)
    }

    /// How far the controllers of channel `ch` put a note under a full one,
    /// in dB: at beat `from`, and at the most up to beat `to`. A controller
    /// with no value yet is full.
    fn db(&self, ch: u8, from: f64, to: f64) -> (f64, f64) {
        let mut db = (0.0, 0.0);
        for number in VOLUMES {
            let Some(points) = self.0.get(&(number, ch)) else { continue };
            let next = points.partition_point(|point| point.0 <= from);
            let first = next.checked_sub(1).map_or(1.0, |last| points[last].1);
            let most = points[next..].iter().take_while(|point| point.0 < to).fold(first, |most, point| most.max(point.1));
            db.0 += 40.0 * first.log10();
            db.1 += 40.0 * most.log10();
        }
        db
    }
}

/// What a score reads the events of the clips with.
struct Reading<'a> {
    switches: HashSet<Key>,
    volumes: Volumes,
    timing: &'a Timing<'a>,
}

/// The start of a note that is not let go yet.
struct Start {
    beat: f64,
    velocity: f32,
    attr: Attr,
}

impl Reading<'_> {
    /// The notes of `events` that sound in the time of the span, cut to it,
    /// by their start and without those on the keys of the switches.
    fn notes_of(&self, events: impl Iterator<Item = MidiEv>) -> Vec<Note> {
        let mut open: HashMap<Key, (usize, Start)> = HashMap::new();
        let mut out: Vec<(usize, Note)> = Vec::new();
        for (index, ev) in events.enumerate() {
            let ended = match ev.kind {
                EventKind::NoteOn { key, vel, ch, attr } if !self.switches.contains(&(key, ch)) => {
                    let start = Start { beat: ev.beat, velocity: vel, attr };
                    open.insert((key, ch), (index, start)).map(|cut| ((key, ch), cut))
                }
                EventKind::NoteOff { key, ch } => open.remove(&(key, ch)).map(|note| ((key, ch), note)),
                _ => None,
            };
            if let Some((key, (index, start))) = ended
                && let Some(note) = self.note(key, &start, ev.beat)
            {
                out.push((index, note));
            }
        }
        out.sort_by_key(|(index, _)| *index);
        out.into_iter().map(|(_, note)| note).collect()
    }

    /// The note of `key` from `start` to beat `to`, when it sounds in the
    /// time of the span.
    fn note(&self, (key, channel): Key, start: &Start, to: f64) -> Option<Note> {
        let (first, end) = self.timing.beats;
        if start.beat >= end || to <= first {
            return None;
        }
        let from = start.beat.max(first);
        let volumes = self.volumes.db(channel, from, to);
        Some(Note {
            key,
            channel,
            attr: start.attr,
            from,
            to: to.min(end),
            struck: self.timing.seconds_at(from),
            released: self.timing.seconds_at(to),
            velocity: start.velocity,
            first_db: velocity_db(start.velocity) + volumes.0,
            loudest_db: velocity_db(start.velocity) + volumes.1,
            held_over: start.beat < first,
        })
    }
}

fn in_span(region: &AudioRegion, timing: &Timing<'_>) -> bool {
    region.start < timing.beats.1 && region.end > timing.beats.0
}

/// Whether the recording of `region` has sound in the time of the span:
/// silence at a place of a recording is a rest.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a frame of a recording")]
fn sounds(region: &AudioRegion, timing: &Timing<'_>) -> bool {
    let rate = f64::from(region.data.sample_rate);
    let into = |beat: f64| timing.tempo.seconds_between(region.start, beat);
    let length = into(region.end);
    let (from, to) = (into(region.start.max(timing.beats.0)), into(region.end.min(timing.beats.1)));
    let (from, to) = if region.direction.is_backward() { (length - to, length - from) } else { (from, to) };
    let frame = |seconds: f64| ((region.offset + seconds) * rate).max(0.0) as usize;
    let floor = paw_engine::db_to_gain(SILENT_DB);
    let found = region.data.channels.iter().any(|channel| {
        let last = frame(to).min(channel.len());
        channel[frame(from).min(last)..last].iter().any(|sample| (sample * region.gain).abs() > floor)
    });
    region.data.release();
    found
}

