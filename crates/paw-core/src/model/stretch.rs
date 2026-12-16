//! How an audio clip is stretched: the mode that the clip keeps, and the
//! limits of a stretch and of a pitch shift that the model checks. The
//! stretcher of paw-core plays them.

use serde::{Deserialize, Serialize};

/// How a clip is stretched: `Tonal` for held and melodic sound,
/// `Percussive` for drums and speech, `Auto` to choose from the sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "StretchMode", description = "How an audio clip is stretched.")]
#[serde(rename_all = "lowercase")]
pub enum StretchMode {
    #[default]
    Auto,
    Tonal,
    Percussive,
}

impl StretchMode {
    pub fn name(self) -> &'static str {
        match self {
            StretchMode::Auto => "auto",
            StretchMode::Tonal => "tonal",
            StretchMode::Percussive => "percussive",
        }
    }
}

/// The shortest and longest a stretch can make a sound: a quarter to four
/// times as long. Past about 0.5 to 2 it is heard.
pub(crate) const RATIO_RANGE: (f64, f64) = (0.25, 4.0);

/// The furthest a pitch moves, in semitones, either way.
pub(crate) const PITCH_RANGE: f64 = 24.0;
