//! The strategies of notes that a `.midi2` clip file holds exactly, for
//! the property tests of paw-model and of paw-core.
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use proptest::collection::btree_map;
use proptest::prelude::*;
use serde_json::{Map, Value};

use super::TPQ;
use crate::model::{Note, NoteAttr};

/// The ticks of a beat, as the files hold them.
pub(crate) const BEAT: i64 = TPQ as i64;

/// A note's `meta`: a tag in any script.
pub(crate) fn meta() -> impl Strategy<Value = Map<String, Value>> {
    btree_map("[a-z]{1,6}", "\\PC{0,8}", 0..3)
        .prop_map(|map| map.into_iter().map(|(key, text)| (key, Value::String(text))).collect())
}

/// No lyric, or a lyric in any script.
fn lyric() -> impl Strategy<Value = Option<String>> {
    prop::option::of("\\PC{0,8}")
}

/// No attribute, or one of any type and data.
pub(crate) fn attr() -> impl Strategy<Value = Option<NoteAttr>> {
    prop::option::of((1u8..=255, any::<u16>()).prop_map(|(kind, data)| NoteAttr { kind, data }))
}

/// A note that starts and ends on a tick, as `(start, end, note)` in ticks:
/// a file holds it exactly.
pub fn note_on_ticks() -> impl Strategy<Value = (i64, i64, Note)> {
    // Most notes start on one of a few beats, so chords are common.
    let start = prop_oneof![3 => (-2i64..8).prop_map(|beat| beat * BEAT), 1 => -2 * BEAT..64 * BEAT];
    (start, 1..8 * BEAT, 0u8..=127, 1u8..=127, meta(), lyric(), attr()).prop_map(
        |(start, length, pitch, velocity, meta, lyric, attr)| {
            let note = Note {
                lyric,
                start: start as f64 / BEAT as f64,
                length: length as f64 / BEAT as f64,
                pitch,
                velocity: crate::model::Velocity(velocity),
                meta,
                id: 0,
                attr,
            };
            (start, start + length, note)
        },
    )
}
