//! The rows of the ruler that the kernel makes from the map of the window:
//! `bars`, the number of each bar (with `relativebar`, the count of `W` or
//! `B` from the cursor; in a scope that counts its own bars, the song's
//! bars on a second line), and `beats`, a tick on each beat over the bars.
//! The glyphs, the styles and the priority come from the row in Lua, so
//! that `paw.ruler.set` changes them.

use paw_types::TempoMap;
use schemars::JsonSchema;
use serde::Deserialize;

use super::super::time::TimeAxis;
use super::RulerMark;
use crate::model::nest::Timing;

/// The time of the window that a ruler counts in: the map of its bars and
/// the beat of that map at beat 0 of the window (`WindowClock::bars`), the
/// song's beats of its beats, and the song's map.
pub(crate) struct Clock<'a> {
    pub bars: (&'a TempoMap, f64),
    pub timing: Timing,
    pub song: &'a TempoMap,
}

impl Clock<'_> {
    /// The bar of a beat of the window, from 1 (`paw.time.bar_of`).
    fn bar_of(&self, beat: f64) -> i64 {
        let (map, origin) = self.bars;
        map.bar_of(beat + origin).saturating_add(1)
    }

    /// How many `W` (ahead) or `B` (behind) reach bar `bar` from the
    /// cursor at `beat`: from inside a bar, the first `B` goes to its own
    /// start (the motion `B`). None for the cursor's own bar.
    fn relative(&self, bar: i64, beat: f64) -> Option<i64> {
        let at = self.bar_of(beat);
        let (map, origin) = self.bars;
        match bar.cmp(&at) {
            std::cmp::Ordering::Greater => Some(bar - at),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Less => Some(at - bar + i64::from(!map.is_bar_line(beat + origin))),
        }
    }
}

/// The row `bars` as its row in Lua gives it: its line, the line of the
/// song's bars (`song`: the second line of the row, when the row has two
/// because the scope counts its own bars), its priority, its
/// glyphs and styles, the numbers of `relativebar`, the bars of the song
/// before bar 1 of the scope, and the beat of the cursor.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct BarsRow {
    pub y: i32,
    pub song: Option<i32>,
    pub priority: f64,
    pub ahead: String,
    pub behind: String,
    pub bar: Option<String>,
    pub cursor: Option<String>,
    pub relative: Option<String>,
    pub relativebar: bool,
    pub bar_offset: i64,
    pub cursor_beat: f64,
}

/// The row `beats`: the line of the bars it is over, its priority, its
/// tick and the style of the tick.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct BeatsRow {
    pub y: i32,
    pub priority: f64,
    pub tick: String,
    pub style: Option<String>,
}

/// The columns that the number of a bar needs: the bars that are too
/// narrow show one number in so many.
const NUMBER_ROOM: f64 = 5.0;

impl BarsRow {
    /// The marks of the bars in sight, each with its line: a number on
    /// each bar, or on one bar in so many when the bars are narrow.
    pub(crate) fn marks(&self, axis: &TimeAxis<'_>, width: i32, clock: &Clock<'_>) -> Vec<(RulerMark, i32)> {
        let (map, origin) = clock.bars;
        let cells = map.bar_length(axis.left() + origin) * axis.zoom();
        #[expect(clippy::cast_possible_truncation, reason = "a count of bars far under the range of i64")]
        let every = (NUMBER_ROOM / cells).ceil().max(1.0) as i64;
        let here = clock.bar_of(self.cursor_beat);
        let mut out = Vec::new();
        let mut last_song = None;
        for (beat, bar) in axis.numbered_lines(clock.bars, width) {
            let Some(bar) = bar.filter(|bar| (bar - 1) % every == 0) else { continue };
            let number = bar - self.bar_offset;
            let (mut label, mut style) = (number.to_string(), self.bar.clone());
            if self.relativebar && bar == here {
                style.clone_from(&self.cursor);
            } else if self.relativebar && let Some(count) = clock.relative(bar, self.cursor_beat) {
                label = format!("{}{count}", if bar > here { &self.ahead } else { &self.behind });
                style.clone_from(&self.relative);
            }
            out.push((self.mark(beat, label, style, format!("bar {number}")), self.y));
            if let Some(y) = self.song {
                let song_bar = clock.song.bar_of(clock.timing.song_beat(beat)).saturating_add(1);
                if last_song != Some(song_bar) {
                    out.push((self.mark(beat, format!("@{song_bar}"), self.bar.clone(), format!("bar @{song_bar} of the song")), y));
                }
                last_song = Some(song_bar);
            }
        }
        out
    }

    fn mark(&self, beat: f64, label: String, style: Option<String>, text: String) -> RulerMark {
        RulerMark { beat, label: Some(label), whole: true, style, priority: self.priority, kind: Some("bar".to_owned()), text: Some(text), ..RulerMark::default() }
    }
}

impl BeatsRow {
    /// A soft tick on each beat in sight that starts no bar, from two
    /// columns a beat.
    pub(crate) fn marks(&self, axis: &TimeAxis<'_>, width: i32, clock: &Clock<'_>) -> Vec<RulerMark> {
        if axis.zoom() < 2.0 {
            return Vec::new();
        }
        axis.numbered_lines(clock.bars, width)
            .into_iter()
            .filter(|(_, bar)| bar.is_none())
            .map(|(beat, _)| RulerMark {
                beat,
                sign: Some(self.tick.clone()),
                soft: true,
                style: self.style.clone(),
                priority: self.priority,
                kind: Some("beat".to_owned()),
                text: Some("beat".to_owned()),
                ..RulerMark::default()
            })
            .collect()
    }
}
