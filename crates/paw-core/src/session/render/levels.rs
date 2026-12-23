//! How loud a part was as a span played, before its fader: stretches that
//! are quiet and stretches with sound, one after the other.

/// The level under which a part is quiet, in dBFS.
pub(super) const QUIET_DB: f64 = -60.0;
/// The shortest quiet stretch, in seconds: a shorter one is a zero crossing
/// of a low note or a gap between two notes, and the sound goes on.
const GAP_SECONDS: f64 = 0.05;

/// A time of the span in seconds, from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stretch {
    pub(super) from: f64,
    pub(super) to: f64,
    /// The peak of a stretch with sound, in dBFS. None for a quiet one.
    pub(super) peak: Option<f64>,
}

/// The stretches of a part, in order and with no space between them. A
/// quiet one follows one with sound, and the reverse.
#[derive(Clone, Debug, Default)]
pub(super) struct Levels(Vec<Stretch>);

impl Levels {
    /// Add the block from `from` to `to`, whose peak is `level` in dBFS.
    pub(super) fn hear(&mut self, from: f64, to: f64, level: f64) {
        let peak = (level > QUIET_DB).then_some(level);
        if let (Some(_), [.., Stretch { peak: Some(_), .. }, gap]) = (peak, self.0.as_slice())
            && gap.peak.is_none()
            && gap.to - gap.from < GAP_SECONDS
        {
            self.0.pop();
        }
        match self.0.last_mut() {
            Some(last) if last.peak.is_some() == peak.is_some() => {
                last.to = to;
                last.peak = last.peak.zip(peak).map(|(so_far, now)| so_far.max(now));
            }
            _ => self.0.push(Stretch { from, to, peak }),
        }
    }

    /// The quiet stretches of `seconds` or more.
    pub(super) fn quiet_for(&self, seconds: f64) -> impl Iterator<Item = &Stretch> {
        self.0.iter().filter(move |stretch| stretch.peak.is_none() && stretch.to - stretch.from >= seconds)
    }

    /// The stretch at time `at`.
    pub(super) fn at(&self, at: f64) -> Option<&Stretch> {
        self.0.get(self.0.partition_point(|stretch| stretch.to <= at))
    }

    /// The first quiet stretch that ends after `at`, with the stretches
    /// before and after it.
    pub(super) fn quiet_after(&self, at: f64) -> Option<(Option<&Stretch>, &Stretch, Option<&Stretch>)> {
        let first = self.0.partition_point(|stretch| stretch.to <= at);
        let index = (first..self.0.len()).find(|&index| self.0[index].peak.is_none())?;
        Some((index.checked_sub(1).map(|before| &self.0[before]), &self.0[index], self.0.get(index + 1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stretches of blocks of `(from, to, level)`.
    fn heard(blocks: &[(f64, f64, f64)]) -> Vec<Stretch> {
        let mut levels = Levels::default();
        for &(from, to, level) in blocks {
            levels.hear(from, to, level);
        }
        levels.0
    }

    fn quiet(from: f64, to: f64) -> Stretch {
        Stretch { from, to, peak: None }
    }

    fn loud(from: f64, to: f64, peak: f64) -> Stretch {
        Stretch { from, to, peak: Some(peak) }
    }

    #[test]
    fn a_short_gap_goes_with_the_sound_around_it() {
        let blocks = [(0.5, 1.0, -20.0), (1.0, 1.04, -70.0), (1.04, 2.0, -10.0)];
        assert_eq!(heard(&blocks), [loud(0.5, 2.0, -10.0)]);
    }

    #[test]
    fn a_stretch_is_quiet_up_to_the_floor() {
        let blocks = [(0.0, 0.5, -90.0), (0.5, 2.0, -10.0), (2.0, 3.0, -61.0), (3.0, 4.0, -59.0)];
        assert_eq!(heard(&blocks), [quiet(0.0, 0.5), loud(0.5, 2.0, -10.0), quiet(2.0, 3.0), loud(3.0, 4.0, -59.0)]);
    }
}
