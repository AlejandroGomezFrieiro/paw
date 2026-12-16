//! What the saved types share for serde: the test that leaves a field out
//! of a file when it has its default value, and the newtypes whose
//! `Default` is not the default of the number in them. The test and
//! [`Factor`] are of `paw-types`, which the chain shares with the engine.
//!
//! A field that is left out when it is default reads back as its default:
//! the field has `#[serde(default, skip_serializing_if = "is_default")]`.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use serde::de::{DeserializeOwned, IntoDeserializer, value};
use serde::{Deserialize, Serialize};

pub(crate) use paw_types::serde_util::is_default;
pub use paw_types::serde_util::Factor;

/// The velocity of a note, 1 to 127, and 100 by default. The files write
/// it as a plain number. The check of a project (`check_notes`) refuses a
/// velocity above 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct Velocity(pub u8);

impl Default for Velocity {
    fn default() -> Self {
        Velocity(100)
    }
}

impl Velocity {
    /// The velocity on the scale 0 to 1 that the engine plays.
    pub fn unit(self) -> f32 {
        f32::from(self.0) / 127.0
    }

    /// The velocity of `unit` on the scale 0 to 1: rounded, and in 1 to 127
    /// so that a note that was played is never silent. NaN is the default
    /// velocity.
    pub fn from_unit(unit: f32) -> Velocity {
        if unit.is_nan() {
            return Velocity::default();
        }
        // The clamp keeps the value in the range of u8 before the cast.
        Velocity((unit * 127.0).round().clamp(1.0, 127.0) as u8)
    }
}

/// The variant of `T` that `word` names, or `None` for a word that `T`
/// does not have: a word of a script read as an enum that serde knows,
/// such as a field that `paw.api` sets by name. The serde names of the enum
/// are the words, so the words and the saved names stay the same.
pub(crate) fn from_word<T: DeserializeOwned>(word: &str) -> Option<T> {
    T::deserialize(IntoDeserializer::<value::Error>::into_deserializer(word)).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::model::{Clip, Note};

    #[test]
    fn a_value_that_a_file_leaves_out_reads_as_its_default_and_saves_the_same() {
        let note: Note = serde_json::from_value(json!({ "start": 0.0, "length": 1.0, "pitch": 60 })).unwrap();
        assert_eq!(note.velocity.0, 100);
        assert_eq!(serde_json::to_value(&note).unwrap()["velocity"], 100, "a note writes its velocity");
        let clip = json!({ "id": 2, "name": "a", "start": 0.0, "length": 4.0, "muted": false, "meta": {},
            "content": { "kind": "midi", "notes": [] } });
        let read: Clip = serde_json::from_value(clip.clone()).unwrap();
        assert_eq!(read.stretch.0, 1.0);
        assert_eq!(serde_json::to_value(&read).unwrap(), clip, "a stretch of 1 is left out");
    }

    #[test]
    fn a_velocity_from_the_unit_scale_is_rounded_and_never_silent() {
        assert_eq!(super::Velocity::from_unit(0.0).0, 1);
        assert_eq!(super::Velocity::from_unit(0.5).0, 64);
        assert_eq!(super::Velocity::from_unit(2.0).0, 127);
        assert_eq!(super::Velocity::from_unit(f32::NAN), super::Velocity::default());
        assert_eq!(super::Velocity(127).unit(), 1.0);
    }
}

