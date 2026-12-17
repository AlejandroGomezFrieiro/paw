//! A clip, its content (notes, controller moves, sound, custom data or a
//! nest), and the notes and the repeats of a looped clip.

use std::path::PathBuf;
use std::sync::Arc;

use paw_types::kinds::KindId;
use paw_types::{Ctl, EventKind, NoteCtl};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::check::in_clip_range;
use super::{
    Clips, CustomContent, Factor, Id, NestId, NestPlay, Notes, NotesDef, Sound, Stack, StretchMode,
    TakeId, Velocity, is_default, kinds, linked, links, takes,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: Id,
    pub name: String,
    /// Position and length on the timeline, in beats.
    pub start: f64,
    pub length: f64,
    pub muted: bool,
    pub content: ClipContent,
    /// Beats over which an audio clip fades in from its start and out to its
    /// end. Two clips fade across each other where one's fade out overlaps
    /// the other's fade in.
    #[serde(default, skip_serializing_if = "is_default")]
    pub fade_in: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub fade_out: f64,
    /// The shape of each fade, from -1 to 1: how the level moves near the
    /// edge of the clip. 0 is a straight line, -1 moves fast at the edge and
    /// 1 slowly (`paw_engine` gives the formula).
    #[serde(default, skip_serializing_if = "is_default")]
    pub fade_in_curve: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub fade_out_curve: f64,
    /// For an audio clip, what it keeps when the tempo before it changes;
    /// `None` is [`Timebase::Time`]. MIDI clips follow beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timebase: Option<Timebase>,
    /// How many times as long as its file an audio clip plays it, at the
    /// file's pitch: 2 is half speed. 1 plays the file as it is.
    #[serde(default, skip_serializing_if = "is_default")]
    pub stretch: Factor,
    /// Semitones an audio clip plays higher than its file (lower below
    /// 0), at the same length.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pitch: f64,
    /// How an audio clip is stretched or shifted (see `stretch.rs`).
    #[serde(default, skip_serializing_if = "is_default")]
    pub stretch_mode: StretchMode,
    /// The tempo an audio clip's sound is at as it is stretched now, which
    /// a clip in [`Timebase::Stretch`] follows: at this tempo it plays at
    /// `stretch`. Recordings know theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_tempo: Option<f64>,
    /// Warp markers of an audio clip, in the order of their moments of the
    /// file: each part of the file between two is stretched on its own
    /// (see `warp.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warp: Vec<WarpMarker>,
    /// The sound that a recording lost because the disk fell behind, in
    /// the order of the file: silence is in the file there, and the sound
    /// after it is on its time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<LostSound>,
    /// An audio clip shifted in pitch keeps its formants (the shape of its
    /// spectrum, which says what vowel is sung), so that a voice does not
    /// sound smaller or larger.
    #[serde(default, skip_serializing_if = "is_default")]
    pub formants: bool,
    /// The clip repeats what it plays from `loop_start` for `loop_length`
    /// beats, over its whole length.
    #[serde(default, rename = "loop", skip_serializing_if = "is_default")]
    pub looped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_length: Option<f64>,
    /// Beats from the clip's start to where the repeated stretch begins: 0,
    /// or less once the start has been trimmed (more than a repeat back is
    /// a repeat less back).
    #[serde(default, skip_serializing_if = "is_default")]
    pub loop_start: f64,
    /// The comp that a MIDI clip is a piece of: the id of the clip that the
    /// comp cut. It says only which comp the piece belongs to. How far a
    /// note plays comes from the pieces as they are now ([`comps::reach`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comp: Option<Id>,
    #[serde(default)]
    pub meta: Map<String, Value>,
    /// The MIDI clip file outside the project's folder that the notes are
    /// read from: the project refers to it and keeps no copy. The first
    /// edit of the notes makes them the project's own (`origin`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
    /// The file outside the project that the notes were copied from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<PathBuf>,
    /// The definition that a linked MIDI clip is an instance of: the clip
    /// holds the notes and controller moves of the definition, and an edit
    /// of them changes each instance (`model/links.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "links::link_id")]
    pub link: Option<linked::Linked<NotesDef>>,
    /// The modifiers of a MIDI clip (`model/modifiers.rs`): what it
    /// changes in its notes as it plays them (a transpose, a velocity
    /// change), without a change of the notes. The stack is on the clip,
    /// not on the notes, so each clip of a link can play the shared notes
    /// in its own way.
    #[serde(default, rename = "modifiers", skip_serializing_if = "Stack::is_empty")]
    pub stack: Stack,
    /// The take of the part's lane that the clip is on (`model/lanes.rs`).
    /// `None` in a clip of a file that names no take, and in a new clip
    /// until the edit that made it ends: the fit then puts it on a lane. A cue keeps the take of the clip that it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take: Option<TakeId>,
    /// The other versions of what the clip plays, and which of them plays
    /// (`model/takes.rs`). `None` for a clip with one take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Arc<takes::ClipTakes>>,
}

/// What an audio clip keeps when the tempo changes. Either way it keeps its
/// length in seconds, so that a recording plays every sample at the time
/// it was recorded at: its end beat follows from the tempo map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Timebase {
    /// Its start stays at the same time in seconds (REAPER's default for
    /// audio items), moving in beats when the tempo before it changes.
    #[default]
    Time,
    /// Its start stays on its beat.
    Beats,
    /// Its start and its length stay on their beats: the sound is
    /// stretched to fit, from the tempo it is at (`source_tempo`).
    Stretch,
}

/// A warp marker: the moment `source` of a clip's file plays where its
/// moment `target` would without the markers, both in seconds of the file,
/// the clip's stretch then applied to both.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub source: f64,
    pub target: f64,
}

/// A stretch of an audio clip's file where a recording lost its sound, in
/// seconds of the file: a start and an end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LostSound {
    pub start: f64,
    pub end: f64,
}

impl Clip {
    /// A clip with the id `id` and the content `content`, at beat 0, of no
    /// length, on no take yet. Other fields take their defaults: a caller
    /// sets them with `Clip { start, length, ..Clip::new(id, content) }`.
    pub fn new(id: Id, content: ClipContent) -> Self {
        Self {
            id,
            name: String::new(),
            start: 0.0,
            length: 0.0,
            muted: false,
            content,
            fade_in: 0.0,
            fade_out: 0.0,
            fade_in_curve: 0.0,
            fade_out_curve: 0.0,
            timebase: None,
            stretch: Factor::default(),
            pitch: 0.0,
            stretch_mode: StretchMode::default(),
            source_tempo: None,
            warp: Vec::new(),
            lost: Vec::new(),
            formants: false,
            looped: false,
            loop_length: None,
            loop_start: 0.0,
            comp: None,
            meta: Map::new(),
            source: None,
            origin: None,
            link: None,
            stack: Stack::default(),
            take: None,
            takes: None,
        }
    }

    /// The stamp of a MIDI clip's notes ([`Notes::stamp`]); `None` for audio.
    pub fn stamp(&self) -> Option<u64> {
        match &self.content {
            ClipContent::Midi { notes, .. } => Some(notes.stamp()),
            ClipContent::Audio { .. } | ClipContent::Custom(_) | ClipContent::Nest { .. } => None,
        }
    }

    /// The beats a looped clip repeats, if it loops.
    pub fn repeat(&self) -> Option<(f64, f64)> {
        let length = self.loop_length.filter(|l| *l > 0.0)?;
        self.looped.then_some((self.loop_start, length))
    }

    /// What the clip plays: its own MIDI or audio, or a custom clip's
    /// sound.
    pub fn playable(&self) -> Option<&ClipContent> {
        match &self.content {
            ClipContent::Custom(custom) => custom.sound.as_ref().map(Sound::content),
            built_in => Some(built_in),
        }
    }
}

/// What a clip holds, as a project file has it.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[schemars(rename = "ClipContentData")]
pub enum ClipContent {
    Midi {
        #[schemars(with = "Vec<Note>")]
        notes: Notes,
        /// Controller, pitch wheel and pressure moves, in the order they happen.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        controls: Vec<Control>,
    },
    Audio {
        file: PathBuf,
        /// Seconds into the file where the clip starts playing.
        offset: f64,
        /// Clip gain in dB.
        gain: f64,
        /// Changes to the sound that its file keeps out of, made in order
        /// (`model/audio_edit.rs`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edits: Vec<super::AudioEdit>,
    },
    /// A clip of a kind that an extension defines. Boxed: the enum stays
    /// as small as it was, and MIDI clips, most clips, pay nothing.
    Custom(Box<CustomContent>),
    /// A nest (subproject) placed here: see `model/nest.rs`.
    Nest {
        nest: NestId,
        /// Beats into the nest where the clip starts (trim and slip change
        /// it).
        #[serde(default, skip_serializing_if = "is_default")]
        offset: f64,
        play: NestPlay,
    },
}

impl ClipContent {
    /// The kind of the clip, as a lane names the kind of its clips.
    pub fn kind_id(&self) -> KindId<kinds::ClipFamily> {
        static BUILT_IN: std::sync::LazyLock<[KindId<kinds::ClipFamily>; 3]> = std::sync::LazyLock::new(|| {
            ["midi", "audio", "nest"].map(|k| k.parse().expect("a built-in clip kind is a word"))
        });
        match self {
            ClipContent::Midi { .. } => BUILT_IN[0].clone(),
            ClipContent::Audio { .. } => BUILT_IN[1].clone(),
            ClipContent::Custom(custom) => custom.kind.clone(),
            ClipContent::Nest { .. } => BUILT_IN[2].clone(),
        }
    }

    /// `midi`, `audio`, or the name of a custom clip's kind.
    pub fn kind(&self) -> &str {
        match self {
            ClipContent::Midi { .. } => "midi",
            ClipContent::Audio { .. } => "audio",
            ClipContent::Custom(custom) => custom.kind.as_str(),
            ClipContent::Nest { .. } => "nest",
        }
    }
}

/// A controller moving to a value at a point in a MIDI clip: a control
/// change, the pitch wheel, pressure, a registered or assignable controller,
/// or a program change. With `key` it belongs to the note on that key
/// alone, as MIDI 2.0 has it: that note's own pitch bend, pressure or
/// controller.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Control {
    /// Beats from the start of the clip; below 0 it is hidden before the
    /// clip's start and not played.
    #[serde(default)]
    pub start: f64,
    #[serde(flatten)]
    pub what: ControlKind,
    /// 0 to 1, or -1 to 1 for pitch bend. Kept as a fraction, so nothing of
    /// a 32-bit value is lost.
    #[serde(default)]
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ControlKind {
    /// A control change by number: 1 is the modulation wheel, 64 the
    /// sustain pedal. With a key, the registered per-note controller of
    /// that number.
    Cc {
        number: u8,
    },
    Bend,
    Pressure,
    /// A registered controller (RPN) by bank and index; per note, by index.
    Registered {
        #[serde(default)]
        bank: u8,
        index: u8,
    },
    /// An assignable controller (NRPN) by bank and index; per note, by index.
    Assignable {
        #[serde(default)]
        bank: u8,
        index: u8,
    },
    /// Choose a sound, with its bank (fourteen bits) if that is given.
    Program {
        program: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bank: Option<u16>,
    },
}

impl Control {
    /// Why this cannot be played, if it cannot.
    pub fn problem(&self) -> Option<&'static str> {
        let range = match self.what {
            ControlKind::Bend => -1.0..=1.0,
            _ => 0.0..=1.0,
        };
        let seven = |n: u8| n < 128;
        // A move before 0 lies before the clip's start, hidden there by a
        // trim of the clip's start, and is not played.
        if !self.start.is_finite() {
            return Some("it needs a start that is a finite number");
        }
        if !in_clip_range(self.start) {
            return Some("a clip holds times up to a million beats from its start");
        }
        if !range.contains(&self.value) {
            return Some("its value is out of range: 0 to 1, or -1 to 1 for pitch bend");
        }
        if self.key.is_some_and(|key| !seven(key)) {
            return Some("keys go up to 127");
        }
        match self.what {
            ControlKind::Cc { number } if !seven(number) => Some("controller numbers go up to 127"),
            ControlKind::Registered { bank, index } | ControlKind::Assignable { bank, index }
                if self.key.is_none() && !(seven(bank) && seven(index)) =>
            {
                Some("a controller's bank and index go up to 127")
            }
            ControlKind::Program { program, bank }
                if !seven(program) || bank.is_some_and(|b| b > 0x3fff) =>
            {
                Some("programs go up to 127 and banks to 16383")
            }
            ControlKind::Program { .. } if self.key.is_some() => {
                Some("a program change belongs to a channel, not to a note")
            }
            _ => None,
        }
    }

    /// The engine's event for this, on a channel.
    pub fn event(&self, ch: u8) -> EventKind {
        let value = self.value;
        if let Some(key) = self.key {
            let ctl = match self.what {
                ControlKind::Bend => NoteCtl::Bend,
                ControlKind::Pressure => NoteCtl::Pressure,
                ControlKind::Cc { number } => NoteCtl::Registered(number),
                ControlKind::Registered { index, .. } => NoteCtl::Registered(index),
                ControlKind::Assignable { index, .. } => NoteCtl::Assignable(index),
                ControlKind::Program { program, bank } => {
                    return EventKind::Program { program, bank, ch };
                }
            };
            return EventKind::NoteControl {
                key,
                ctl,
                value,
                ch,
            };
        }
        let ctl = match self.what {
            ControlKind::Cc { number } => Ctl::Cc(number),
            ControlKind::Bend => Ctl::Bend,
            ControlKind::Pressure => Ctl::Pressure,
            ControlKind::Registered { bank, index } => Ctl::Registered(bank, index),
            ControlKind::Assignable { bank, index } => Ctl::Assignable(bank, index),
            ControlKind::Program { program, bank } => {
                return EventKind::Program { program, bank, ch };
            }
        };
        EventKind::Control { ctl, value, ch }
    }

    /// What an engine event is as a controller move at `start`: nothing for notes.
    pub fn from_event(start: f64, kind: EventKind) -> Option<Self> {
        let (what, value, key) = match kind {
            EventKind::Control { ctl, value, .. } => (
                match ctl {
                    Ctl::Cc(number) => ControlKind::Cc { number },
                    Ctl::Bend => ControlKind::Bend,
                    Ctl::Pressure => ControlKind::Pressure,
                    Ctl::Registered(bank, index) => ControlKind::Registered { bank, index },
                    Ctl::Assignable(bank, index) => ControlKind::Assignable { bank, index },
                },
                value,
                None,
            ),
            EventKind::NoteControl {
                key, ctl, value, ..
            } => (
                match ctl {
                    NoteCtl::Bend => ControlKind::Bend,
                    NoteCtl::Pressure => ControlKind::Pressure,
                    NoteCtl::Registered(index) => ControlKind::Registered { bank: 0, index },
                    NoteCtl::Assignable(index) => ControlKind::Assignable { bank: 0, index },
                },
                value,
                Some(key),
            ),
            EventKind::Program { program, bank, .. } => {
                (ControlKind::Program { program, bank }, 0.0, None)
            }
            EventKind::NoteOn { .. } | EventKind::NoteOff { .. } | EventKind::AllNotesOff => {
                return None;
            }
        };
        Some(Self {
            start,
            what,
            value,
            key,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Note {
    /// Beats from the start of the clip. A note before 0 (or from the clip's
    /// length on) is hidden by a trim of the clip's edge: kept, but not
    /// played until the edge is dragged out over it again.
    pub start: f64,
    pub length: f64,
    /// MIDI note number, 60 is middle C.
    pub pitch: u8,
    /// 1 to 127.
    #[serde(default)]
    pub velocity: Velocity,
    /// Free-form data for extensions, such as the phonemes of a voice. It
    /// travels with the note through edits, unlike data kept beside the
    /// clip's note list.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
    /// The words sung on the note, as plain text: a syllable, a word, or a
    /// phrase. A MIDI file keeps it as a lyric event at the note's start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyric: Option<String>,
    /// What names the note within its clip for as long as it lives, however
    /// it is moved or changed (`paw://clip/7/note/41`). 0 until the session
    /// gives it one, which it does to every note that has none, or shares
    /// one with a note before it, before the edit is played or kept.
    #[serde(default, skip_serializing_if = "is_default")]
    pub id: u64,
    /// The MIDI 2.0 attribute its note-on carries, such as an articulation
    /// of the orchestral articulation profile (M2-123); `None` for none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_attr"
    )]
    pub attr: Option<NoteAttr>,
}

/// A note's MIDI 2.0 attribute: `{ "type": 17, "data": 40960 }`. Type 0
/// means none, and a note never keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteAttr {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub data: u16,
}

impl From<NoteAttr> for paw_types::Attr {
    fn from(a: NoteAttr) -> Self {
        paw_types::Attr {
            kind: a.kind,
            data: a.data,
        }
    }
}

impl NoteAttr {
    /// The attribute of an engine event's note-on, `None` for none.
    pub fn of(attr: paw_types::Attr) -> Option<Self> {
        (!attr.is_none()).then_some(NoteAttr {
            kind: attr.kind,
            data: attr.data,
        })
    }
}

/// An attribute as given: a table of `type` and `data`, or nothing (`false`,
/// `null`, an empty table, or type 0).
pub fn de_attr<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NoteAttr>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Attr(NoteAttr),
        Flag(bool),
        Empty(Vec<Value>),
        Unit(()),
    }
    match Given::deserialize(d) {
        Ok(Given::Attr(a)) => Ok((a.kind != 0).then_some(a)),
        Ok(Given::Flag(false)) | Ok(Given::Unit(())) => Ok(None),
        Ok(Given::Empty(list)) if list.is_empty() => Ok(None),
        _ => Err(serde::de::Error::custom(
            "a note's attribute is `{ type = 0 to 255, data = 0 to 65535 }`, or false for none",
        )),
    }
}

/// Where each repeat of a looped clip begins and ends, from the clip's
/// start, for a repeated stretch beginning at `from` and `period` long, in
/// a clip `length` long: the first begins at or before 0, the last ends
/// at `length` or later. In beats for MIDI, in seconds for sound.
///
/// At most [`MAX_REPEATS`] repeats come, so a tiny period in a long clip
/// cannot make the walk run for ever. The repeats after that are not given.
pub fn repeats(from: f64, period: f64, length: f64) -> impl Iterator<Item = (f64, f64)> {
    // The repeat the clip's start falls in.
    let first = from - period * (from / period).ceil();
    let count = if period > 0.0 {
        (((length - first) / period).ceil().max(0.0) as usize).min(MAX_REPEATS)
    } else {
        0
    };
    (0..count).map(move |k| {
        let a = first + k as f64 * period;
        (a, first + (k + 1) as f64 * period)
    })
}

/// The most repeats of a looped clip that one walk of [`repeats`] gives. A
/// song of 100 000 beats with a loop of 1 beat is under it by half, and
/// it is 36 hours at 120 BPM. A real clip never loops so often, and
/// 65 536 pairs of numbers take about 1 MB, so a refused or tiny loop
/// cannot make a walk of 10^12 steps. It is the bound of the chord reading too.
pub(crate) const MAX_REPEATS: usize = 65_536;

impl Clip {
    /// About how many bytes the clip holds that `before` (the same clip in
    /// an earlier state) does not share with it: of its notes, the runs it
    /// does not share (see [`Notes`]).
    pub(super) fn weight_over(&self, before: Option<&Clip>) -> usize {
        use std::mem::size_of;
        size_of::<Clip>()
            + match &self.content {
                ClipContent::Midi { notes, controls } => {
                    let was = match before.map(|c| &c.content) {
                        Some(ClipContent::Midi { notes, .. }) => Some(notes),
                        _ => None,
                    };
                    notes.weight_over(was) + controls.capacity() * size_of::<Control>()
                }
                // Its data, media and signals are shared behind `Arc`s.
                ClipContent::Audio { .. } | ClipContent::Custom(_) | ClipContent::Nest { .. } => 0,
            }
    }
}

/// Where a part's clips may differ from `before` (the same part in another
/// state, or `None` for a new part): `before`'s clips in that stretch, and
/// the places of `clips` in it. Every clip outside it is the very same in
/// both, found by the runs they share (see [`Clips::changed`]).
pub fn changed_clips<'a>(
    before: Option<&'a Clips>,
    clips: &Clips,
) -> (Vec<&'a Arc<Clip>>, std::ops::Range<usize>) {
    match before {
        Some(before) => {
            let (old, new) = clips.changed(before);
            (before.range(old).collect(), new)
        }
        None => (Vec::new(), 0..clips.len()),
    }
}

/// Give every note of a list that has no id, or the id of a note before it,
/// the next free one. Returns whether any changed. The same notes are always
/// given the same ids, so a state written without them (a file written
/// by hand, a step of the undo history) comes back with the ids it had.
pub fn name_notes(notes: &mut Notes) -> bool {
    let unnamed = notes.unnamed();
    if unnamed.is_empty() {
        return false;
    }
    // Past every id there is, so no id given clashes with one further on.
    let next = notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
    for (i, id) in unnamed.into_iter().zip(next..) {
        notes[i].id = id;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MAX_BEATS;

    #[test]
    fn a_tiny_period_gives_a_bounded_number_of_repeats() {
        assert_eq!(repeats(0.0, 1e-9, MAX_BEATS).count(), MAX_REPEATS);
        assert_eq!(repeats(0.0, 1e-300, 1.0).count(), MAX_REPEATS);
    }

    #[test]
    fn a_real_loop_gives_each_of_its_repeats() {
        let all: Vec<_> = repeats(0.0, 2.0, 5.0).collect();
        assert_eq!(all, [(0.0, 2.0), (2.0, 4.0), (4.0, 6.0)]);
        assert_eq!(repeats(0.0, 0.0, 5.0).count(), 0);
    }
}

#[cfg(test)]
mod note_ids {
    use super::*;

    fn note(pitch: u8, id: u64) -> Note {
        Note { start: 0.0, length: 1.0, pitch, velocity: Velocity(100), meta: Map::new(), lyric: None, id, attr: None }
    }

    #[test]
    fn notes_without_an_id_get_the_next_free_ones_and_the_same_ones_again() {
        let mut notes = Notes::from(vec![note(60, 0), note(62, 0), note(64, 0)]);
        assert!(name_notes(&mut notes));
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(!name_notes(&mut notes), "named notes are left alone");
        let mut again = Notes::from(vec![note(60, 0), note(62, 0), note(64, 0)]);
        name_notes(&mut again);
        assert_eq!(again, notes, "the same notes, the same ids");
    }

    #[test]
    fn a_copy_next_to_its_original_gets_an_id_of_its_own() {
        let mut notes = Notes::from(vec![note(60, 7), note(60, 7), note(62, 3), note(65, 0)]);
        assert!(name_notes(&mut notes));
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [7, 8, 3, 9]);
    }

    #[test]
    fn a_note_without_an_id_is_written_without_one() {
        let text = serde_json::to_string(&note(60, 0)).unwrap();
        assert!(!text.contains("\"id\""), "{text}");
        let back: Note = serde_json::from_str(&serde_json::to_string(&note(60, 4)).unwrap()).unwrap();
        assert_eq!(back.id, 4);
    }
}
