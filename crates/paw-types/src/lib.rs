//! The value types that the project model and the audio engine share.
//!
//! Notes and controllers as MIDI 2.0 events ([`event`]), their wire format
//! ([`ump`]) and their MIDI 1.0 forms ([`midi_form`]), the tempo map
//! ([`tempo`]), the events of a part as it plays them ([`played`]), where
//! a launch lands ([`quantize`]), a time on the schedule clock
//! ([`schedule`]), the values of
//! automation and state lanes ([`automation`]), decibels ([`gain`]) and the
//! names of pitches ([`pitch`]) and of the attributes of notes
//! ([`articulation`]), the families of kinds with their
//! registry ([`kinds`]), the type of a stream ([`stream`]), and the chain
//! of devices with its ids and its table of kinds of split ([`chain`],
//! [`ids`]), and the free names of files, lanes and subprojects
//! ([`names`]).
//!
//! The crate has no audio, no threads and no calls to the operating system,
//! so that it builds for `wasm32-unknown-unknown`. `paw-engine` plays these
//! values; `paw-core`'s model keeps them.

pub mod articulation;
pub mod automation;
pub mod chain;
pub mod event;
pub mod gain;
pub mod ids;
pub mod kinds;
pub mod load;
pub mod midi_form;
pub mod names;
pub mod pitch;
pub mod played;
pub mod quantize;
pub mod schedule;
pub mod serde_util;
pub mod stream;
pub mod tempo;
pub mod ump;

pub use event::{Attr, Ctl, EventKind, NOTE_BEND_RANGE, NoteCtl};
pub use quantize::Quantize;
pub use tempo::{SigPoint, TempoMap, TempoPoint};
