//! The edit list of an audio clip: the changes to its sound that leave its
//! file as it is, in order. The clip plays a version of its file made with
//! them.

use serde::{Deserialize, Serialize};

/// One change in an audio clip's edit list. Times are seconds of the sound
/// as the edits before it left it, which is the file's time for all but
/// what comes after a `reverse`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AudioEdit {
    /// The whole sound backwards.
    Reverse,
    /// A gain in dB from `from` to `to` seconds.
    Gain { from: f64, to: f64, db: f64 },
    /// Samples drawn over the sound's from `at` seconds, in one channel (0
    /// or 1), or in both when `channel` is not given.
    Pencil {
        at: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        channel: Option<u8>,
        values: Vec<f32>,
    },
}

/// What a list asks of the samples, checked: an error says which edit
/// cannot be made.
pub(crate) fn check_audio_edits(edits: &[AudioEdit]) -> anyhow::Result<()> {
    for edit in edits {
        match edit {
            AudioEdit::Reverse => {}
            AudioEdit::Gain { from, to, db } => {
                if !(from.is_finite() && to.is_finite() && db.is_finite()) || from > to || *from < 0.0 {
                    anyhow::bail!("a gain edit needs 0 <= from <= to and a gain in dB");
                }
            }
            AudioEdit::Pencil { at, channel, values } => {
                if !at.is_finite() || *at < 0.0 || channel.is_some_and(|c| c > 1) {
                    anyhow::bail!("a pencil edit needs a time at or after 0 and channel 0 or 1");
                }
                if values.iter().any(|v| !v.is_finite()) {
                    anyhow::bail!("a pencil edit's samples are numbers");
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_cannot_be_made_says_which_edit() {
        assert!(check_audio_edits(&[AudioEdit::Gain { from: 2.0, to: 1.0, db: 0.0 }]).is_err());
        assert!(check_audio_edits(&[AudioEdit::Pencil { at: 0.0, channel: Some(2), values: vec![] }]).is_err());
        assert!(check_audio_edits(&[AudioEdit::Reverse]).is_ok());
    }
}
