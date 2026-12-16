//! What the meter of a strip reads after its fader: the peak, the RMS
//! level or the momentary loudness.

use paw_types::gain::db_to_gain;

use crate::plan::{LOUDNESS_FLOOR, LoudnessSpec, LoudnessWindow, METER_FLOOR, PowerWindow, WindowSpec};

/// The time over which the RMS reading of a strip takes the mean power.
const RMS_SECONDS: f64 = 0.3;
/// The time of the momentary loudness of EBU R 128.
const MOMENTARY_SECONDS: f64 = 0.4;

/// What the meter of each strip shows. Live playback takes it from
/// [`Msg::SetStripMeter`](crate::Msg::SetStripMeter). The peak is measured
/// in each mode: the peak hold and the light of full scale read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, strum::EnumString)]
#[strum(serialize_all = "lowercase", parse_err_ty = anyhow::Error, parse_err_fn = StripMeter::unknown)]
pub enum StripMeter {
    /// The highest sample, held and falling.
    #[default]
    Peak,
    /// The RMS level of each channel over the last 300 ms.
    Rms,
    /// The momentary loudness of EBU R 128 (BS.1770, both channels, the
    /// last 400 ms), on both channels, as a level whose dB are the LUFS.
    Lufs,
}

impl StripMeter {
    fn unknown(word: &str) -> anyhow::Error {
        anyhow::anyhow!("a strip meter is \"peak\", \"rms\" or \"lufs\", not `{word}`")
    }
}

/// The windows of each strip meter at the sample rate of an engine.
#[derive(Clone, Copy)]
pub(super) struct StripSpec {
    rms: WindowSpec,
    momentary: LoudnessSpec,
}

impl StripSpec {
    pub(super) fn new(rate: f64) -> Self {
        Self { rms: WindowSpec::new(rate, RMS_SECONDS), momentary: LoudnessSpec::new(rate, MOMENTARY_SECONDS) }
    }
}

/// The state of the meter of one strip for the modes other than the peak.
/// On the audio thread: it allocates nothing.
#[derive(Default)]
pub(super) struct StripLevels {
    /// The mode of the last block that it measured. A change of mode starts
    /// the windows empty.
    mode: StripMeter,
    rms: [PowerWindow; 2],
    momentary: LoudnessWindow,
}

impl StripLevels {
    /// Forget what was measured: the next block starts the windows empty.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Add a block after the fader, and give the reading of `mode` as a
    /// linear level of each channel, or `None` for [`StripMeter::Peak`]. A
    /// level under [`METER_FLOOR`] reads exactly 0.
    pub(super) fn measure(&mut self, mode: StripMeter, left: &[f32], right: &[f32], spec: &StripSpec) -> Option<[f32; 2]> {
        if mode != self.mode {
            *self = Self { mode, ..Self::default() };
        }
        let frames = u32::try_from(left.len()).unwrap_or(u32::MAX);
        let levels = match mode {
            StripMeter::Peak => return None,
            StripMeter::Rms => {
                let [l, r] = [left, right].map(|buf| buf.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>());
                [self.rms[0].add(l, frames, &spec.rms), self.rms[1].add(r, frames, &spec.rms)].map(|power| power.sqrt() as f32)
            }
            StripMeter::Lufs => {
                let loudness = self.momentary.add(left, right, &spec.momentary);
                let level = if loudness <= LOUDNESS_FLOOR { 0.0 } else { db_to_gain(f64::from(loudness)) };
                [level; 2]
            }
        };
        Some(levels.map(|level| if level < METER_FLOOR { 0.0 } else { level }))
    }
}
