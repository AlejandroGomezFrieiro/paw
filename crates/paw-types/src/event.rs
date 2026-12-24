//! Note and controller events, as values: what a clip holds, what a
//! device is sent and what a port reads.
//!
//! The events are those of MIDI 2.0, at its resolution: velocities and
//! controller values are fractions, not seven-bit steps, and a controller
//! can belong to one note as well as to a channel. [`crate::ump`] turns
//! them into Universal MIDI Packets and back; MIDI 1.0 is the same events
//! with less detail.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use serde::{Deserialize, Serialize};

/// A controller of a whole channel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ctl {
    /// A control change by index: 1 is the modulation wheel, 64 the
    /// sustain pedal. Values run from 0 to 1.
    Cc(u8),
    /// The pitch wheel, from -1 to 1 with 0 at rest.
    Bend,
    /// Channel pressure (aftertouch), from 0 to 1.
    Pressure,
    /// A registered controller (an RPN in MIDI 1.0) by bank and index, 0 to 1.
    Registered(u8, u8),
    /// An assignable controller (an NRPN in MIDI 1.0) by bank and index, 0 to 1.
    Assignable(u8, u8),
}

/// A controller of one sounding note.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum NoteCtl {
    /// The note's own pitch bend, from -1 to 1 over [`NOTE_BEND_RANGE`]
    /// semitones each way.
    Bend,
    /// The note's own pressure (polyphonic aftertouch), from 0 to 1.
    Pressure,
    /// A registered per-note controller by index, 0 to 1. The indexes mean
    /// what the control changes of the same number mean: 7 volume, 10 pan,
    /// 74 brightness.
    Registered(u8),
    /// An assignable per-note controller by index, 0 to 1.
    Assignable(u8),
}

/// How far a note's own pitch bend reaches, in semitones each way: the
/// default of MIDI 2.0 and of MPE.
pub const NOTE_BEND_RANGE: f64 = 48.0;

/// The attribute a MIDI 2.0 note-on may carry: its type and sixteen bits
/// of data. Type 0 is none; 3 is a pitch in 7.9; 0x10 to 0x1F are the
/// articulations of the orchestral articulation profile (M2-123), which
/// give the data's top bits as subclass and variation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Attr {
    pub kind: u8,
    pub data: u16,
}

impl Attr {
    pub const NONE: Attr = Attr { kind: 0, data: 0 };

    pub fn is_none(self) -> bool {
        self.kind == 0
    }

    /// As one number, type above data: what a Lua device sees.
    pub fn packed(self) -> u32 {
        if self.is_none() {
            0
        } else {
            (self.kind as u32) << 16 | self.data as u32
        }
    }

    pub fn from_packed(packed: u32) -> Attr {
        match (packed >> 16) as u8 {
            0 => Attr::NONE,
            kind => Attr {
                kind,
                data: packed as u16,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EventKind {
    /// A note starts. Its attribute reaches what takes MIDI 2.0 (ports,
    /// plugins that take it, Lua devices) and is dropped for MIDI 1.0.
    NoteOn {
        key: u8,
        vel: f32,
        ch: u8,
        attr: Attr,
    },
    NoteOff {
        key: u8,
        ch: u8,
    },
    Control {
        ctl: Ctl,
        value: f64,
        ch: u8,
    },
    /// A controller of the note sounding on `key`.
    NoteControl {
        key: u8,
        ctl: NoteCtl,
        value: f64,
        ch: u8,
    },
    /// Choose a sound by number, with the bank it is in (fourteen bits)
    /// when that is said too.
    Program {
        program: u8,
        bank: Option<u16>,
        ch: u8,
    },
    AllNotesOff,
}

impl EventKind {
    /// The MIDI channel, from 0, of a message that has one.
    pub fn channel(&self) -> Option<u8> {
        match *self {
            EventKind::NoteOn { ch, .. }
            | EventKind::NoteOff { ch, .. }
            | EventKind::Control { ch, .. }
            | EventKind::NoteControl { ch, .. }
            | EventKind::Program { ch, .. } => Some(ch),
            EventKind::AllNotesOff => None,
        }
    }

    /// The same message on another channel, from 0; as it is with `None`.
    pub fn on_channel(self, ch: Option<u8>) -> EventKind {
        let Some(to) = ch else { return self };
        match self {
            EventKind::NoteOn { key, vel, attr, .. } => EventKind::NoteOn {
                key,
                vel,
                ch: to,
                attr,
            },
            EventKind::NoteOff { key, .. } => EventKind::NoteOff { key, ch: to },
            EventKind::Control { ctl, value, .. } => EventKind::Control { ctl, value, ch: to },
            EventKind::NoteControl {
                key, ctl, value, ..
            } => EventKind::NoteControl {
                key,
                ctl,
                value,
                ch: to,
            },
            EventKind::Program { program, bank, .. } => EventKind::Program {
                program,
                bank,
                ch: to,
            },
            EventKind::AllNotesOff => EventKind::AllNotesOff,
        }
    }
}
