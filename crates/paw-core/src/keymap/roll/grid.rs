//! The lines of the note grid of a window of the piano roll, as
//! `paw.timegrid` makes them for a grid with no folds and no scope: a line
//! each step from the start of each bar, the second line of each pair
//! later by the swing, and each bar line a line. The kernel walks them
//! for `h` and `l` with no call into Lua.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::clipfile::TPQ;

/// A meter change: from the tick `tick`, bars of `num`/`den`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "GridMeter")]
pub(crate) struct Meter {
    pub tick: i64,
    pub num: i64,
    pub den: i64,
}

impl Meter {
    /// The ticks of a bar of the meter.
    fn bar(self) -> i64 {
        let quarter = i64::from(TPQ);
        ((2 * self.num * 4 * quarter + self.den) / (2 * self.den)).max(1)
    }
}

/// A step of the grid: `num / den` ticks (`den` is 1 when the step is a
/// whole number of ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "GridStep")]
pub(crate) struct Step {
    pub num: i64,
    pub den: i64,
}

/// The note grid of a window (`paw.roll_window.grid`), when its setting is
/// a note value or the bar lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RollGrid")]
pub(crate) struct NoteGrid {
    /// The step of a line, or none for the bar lines alone.
    #[serde(default)]
    pub step: Option<Step>,
    /// With no step, the bars of a cell: 0 or 1 for one bar, or a group of
    /// 2, 4, 8 or 16 bars that starts again at each meter change.
    #[serde(default)]
    pub bars: i64,
    /// The ticks that the second line of each pair moves later.
    #[serde(default)]
    pub swing: i64,
    /// The meter changes in order (4/4 from tick 0 when empty).
    #[serde(default)]
    pub meter: Vec<Meter>,
}

const FOUR: Meter = Meter { tick: 0, num: 4, den: 4 };

impl NoteGrid {
    /// True when each step and each bar is one tick or more, as the walk
    /// divides by them, and a group is 16 bars or fewer, as the walk
    /// multiplies a bar by it.
    pub(crate) fn is_valid(&self) -> bool {
        let step = self.step.is_none_or(|step| step.num > 0 && step.den > 0);
        step && (0..=16).contains(&self.bars) && self.meter.iter().all(|meter| meter.num > 0 && meter.den > 0)
    }

    /// The bar that holds the tick `t`: its start, and the start of the
    /// next bar.
    fn bar(&self, t: i64) -> (i64, i64) {
        let at = self.meter.partition_point(|m| m.tick <= t).saturating_sub(1);
        let meter = self.meter.get(at).copied().unwrap_or(FOUR);
        let length = meter.bar();
        let start = meter.tick + (t - meter.tick).div_euclid(length) * length;
        let after = self.meter.get(at + 1).map_or(start + length, |change| (start + length).min(change.tick));
        (start, after)
    }

    /// The group of `bars` bars that holds the tick `t`: its start, and
    /// the start of the next group.
    fn group(&self, t: i64) -> (i64, i64) {
        let (start, after) = self.bar(t);
        if self.bars <= 1 {
            return (start, after);
        }
        let at = self.meter.partition_point(|m| m.tick <= t).saturating_sub(1);
        let meter = self.meter.get(at).copied().unwrap_or(FOUR);
        let length = meter.bar();
        let index = (start - meter.tick).div_euclid(length);
        let first = meter.tick + index.div_euclid(self.bars) * self.bars * length;
        let last = self.meter.get(at + 1).map_or(first + self.bars * length, |change| (first + self.bars * length).min(change.tick));
        (first, last)
    }

    /// The line `j` of the bar from `start` up to `after`, or none when the
    /// bar has no such line.
    fn note_line(&self, step: Step, start: i64, after: i64, j: i64) -> Option<i64> {
        let mut at = start + (2 * j * step.num + step.den).div_euclid(2 * step.den);
        if j.rem_euclid(2) == 1 {
            at += self.swing;
        }
        (at < after).then_some(at)
    }

    /// The index in its bar of the line of the grid with no swing at the
    /// tick `t`, with the start of the bar and the start of the next one.
    fn straight_line(&self, t: i64) -> Option<(i64, i64, i64)> {
        let step = self.step.filter(|_| self.swing != 0 && t >= 0)?;
        let (start, after) = self.bar(t);
        let j = (2 * (t - start) * step.den + step.num).div_euclid(2 * step.num);
        (start + (2 * j * step.num + step.den).div_euclid(2 * step.den) == t).then_some((j, start, after))
    }

    /// Where the line of the grid with no swing at the tick `t` is in this
    /// grid, or `t` when no line is there.
    pub(crate) fn swung(&self, t: i64) -> i64 {
        let line = self.straight_line(t).zip(self.step);
        line.and_then(|((j, start, after), step)| self.note_line(step, start, after, j)).unwrap_or(t)
    }

    /// Where the line of this grid at the tick `t` is with no swing, or `t`
    /// when no line is there: a page has the lines of the straight grid.
    pub(crate) fn straight(&self, t: i64) -> i64 {
        let plain = t - self.swing;
        if plain >= 0 && plain != t && self.swung(plain) == t { plain } else { t }
    }

    /// The last line at or before the tick `t`.
    fn floor(&self, t: i64) -> i64 {
        if t <= 0 {
            return 0;
        }
        let Some(step) = self.step else { return self.group(t).0 };
        let (start, after) = self.bar(t);
        let j = ((t - start) * step.den).div_euclid(step.num);
        let line = (j.max(1) - 1..=j + 1).rev().find_map(|i| self.note_line(step, start, after, i).filter(|&at| at <= t));
        line.unwrap_or(start).max(0)
    }

    /// The first line at or after the tick `t`.
    fn ceil(&self, t: i64) -> i64 {
        if t <= 0 {
            return 0;
        }
        let Some(step) = self.step else {
            let (start, after) = self.group(t);
            return if t == start { start } else { after };
        };
        let (start, after) = self.bar(t);
        if t == start {
            return start;
        }
        let j = ((t - start) * step.den).div_euclid(step.num);
        (j..=j + 2).find_map(|i| self.note_line(step, start, after, i).filter(|&at| at >= t)).unwrap_or(after)
    }

    /// The line after the tick `t`.
    pub(crate) fn next(&self, t: i64) -> i64 {
        self.ceil(t + 1)
    }

    /// The line before the tick `t`, or 0.
    pub(crate) fn prev(&self, t: i64) -> i64 {
        self.floor(t.max(1) - 1)
    }

    /// The lines from the tick `from` up to the tick `to`, `to` not
    /// included (`Grid:lines` of `paw.timegrid`).
    pub(crate) fn lines(&self, from: i64, to: i64) -> impl Iterator<Item = i64> + '_ {
        let first = self.ceil(from);
        std::iter::successors(Some(first), move |&t| Some(self.next(t)).filter(|&after| after > t)).take_while(move |&t| t < to)
    }

    /// The step of the grid in ticks at tick 0: its step, else the bar
    /// there (`paw.timegrid.step_of`).
    pub(crate) fn step_ticks(&self) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "a tick count far under 2^52")]
        match self.step {
            Some(step) => step.num as f64 / step.den as f64,
            None => {
                let (start, after) = self.group(0);
                (after - start) as f64
            }
        }
    }
}

#[cfg(test)]
mod tests;
