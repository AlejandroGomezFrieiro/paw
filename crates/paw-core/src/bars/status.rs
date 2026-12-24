//! The status row: the segments that Lua describes (`paw.statusline`),
//! fitted to the width of the screen and drawn by the kernel. A segment is
//! text that Lua gave, a value that the kernel binds and formats on each
//! frame ([`Bound`]), or text that Lua gives again at an interval
//! ([`Source::Asked`]). A frame while the song plays draws the row again
//! with no call into Lua.

use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::clock::ScheduleTime;
use crate::rows::BlockPath;
use paw_scene::cells::{fit, text_width};

/// A piece of text and the highlight group that it is drawn in.
pub(crate) type Piece = (String, String);

/// A value that the kernel reads on each frame and formats itself.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(tag = "value", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Bound {
    /// The state of the transport and the place of the playhead, or the
    /// beats of a count-in.
    Transport,
    /// The time of the playhead in minutes and seconds.
    Clock,
    /// The tempo and the signature at the playhead.
    Tempo,
    /// The load of the engine, and the dropouts since it started.
    Cpu,
    /// The backend of the engine, its rate and its block.
    Engine { backend: String, rate: f64, buffer: u32 },
    /// The take that records, while one does.
    Take,
    /// The part that the cursor is on, and the name of the clip under it.
    Cursor,
    /// The keys that wait for more keys, as the seat that draws typed them.
    Keys,
}

/// What the cursor is on, as the status row names it: the name of its
/// part, the name of the clip under it when that clip has a name, and its
/// place in the song, in beats.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CursorShown {
    pub part: Option<String>,
    pub clip: Option<String>,
    pub beat: f64,
}

/// A segment of the status row as Lua gives it.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SegmentIn {
    /// How late the segment goes when the row is too long: higher goes
    /// first, 0 never.
    #[serde(default)]
    pub rank: u32,
    /// A coloured label: one space separates it from the next segment.
    #[serde(default)]
    pub pill: bool,
    /// The segment whose last piece is cut before any segment goes.
    #[serde(default)]
    pub name: bool,
    /// The letter of the section that the segment is in.
    pub section: String,
    /// The text of the segment, or the last text that Lua gave for it.
    #[serde(default)]
    pub pieces: Vec<Piece>,
    /// The value that the kernel formats on each frame, in place of the
    /// pieces.
    #[serde(default)]
    pub bind: Option<Bound>,
    /// Lua gives the pieces again at most each `every` milliseconds
    /// between whole frames (`paw._kernel.status`), with the number `id`.
    #[serde(default)]
    pub every: Option<f64>,
    #[serde(default)]
    pub id: Option<u32>,
}

/// Where the text of a segment comes from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    /// Text that Lua gave at the last whole frame.
    Text(Vec<Piece>),
    /// A value that the kernel formats on each frame.
    Bound(Bound),
    /// Text that Lua gives again at an interval: `asked` is when the kernel
    /// last had it.
    Asked { id: u32, every: Duration, pieces: Vec<Piece>, asked: Option<ScheduleTime> },
}

/// A segment of the status row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Segment {
    pub rank: u32,
    pub pill: bool,
    pub name: bool,
    pub section: String,
    pub source: Source,
}

/// A segment that is not possible.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub(crate) enum SegmentError {
    #[error("a status segment of section {0} has both a bound value and pieces")]
    BoundWithPieces(String),
    #[error("a status segment of section {0} that Lua gives again has no id")]
    EveryWithoutId(String),
    #[error("a status segment of section {0} has a bound value and an interval")]
    BoundWithEvery(String),
    #[error("a status segment of section {0} is given again every {1} ms: the interval is a number of milliseconds from 1 to a day")]
    Interval(String, f64),
}

/// The longest interval of a segment that Lua gives again: a day.
const LONGEST_EVERY_MS: f64 = 86_400_000.0;

/// The interval `ms` of a segment of `section`, from 1 ms to a day.
fn interval(ms: f64, section: &str) -> Result<Duration, SegmentError> {
    if !(1.0..=LONGEST_EVERY_MS).contains(&ms) {
        return Err(SegmentError::Interval(section.to_owned(), ms));
    }
    Ok(Duration::from_secs_f64(ms / 1000.0))
}

impl TryFrom<SegmentIn> for Segment {
    type Error = SegmentError;

    fn try_from(segment: SegmentIn) -> Result<Self, SegmentError> {
        let SegmentIn { rank, pill, name, section, pieces, bind, every, id } = segment;
        let source = match (bind, every, id) {
            (Some(_), Some(_), _) => return Err(SegmentError::BoundWithEvery(section)),
            (Some(_), None, _) if !pieces.is_empty() => return Err(SegmentError::BoundWithPieces(section)),
            (Some(bound), None, _) => Source::Bound(bound),
            (None, Some(_), None) => return Err(SegmentError::EveryWithoutId(section)),
            (None, Some(ms), Some(id)) => Source::Asked { id, every: interval(ms, &section)?, pieces, asked: None },
            (None, None, _) => Source::Text(pieces),
        };
        Ok(Self { rank, pill, name, section, source })
    }
}

/// The separators between segments: between two sections, between two
/// segments of one section, and the highlight group of both. An empty
/// separator is one space.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Separators {
    pub section: String,
    pub component: String,
    pub style: String,
}

/// The characters of the bound values and of a cut text.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct StatusGlyphs {
    pub rec: String,
    pub play: String,
    pub stop: String,
    /// A cell filled from the bottom, one eighth to eight.
    pub eighths: Vec<String>,
    pub ellipsis: String,
}

impl Default for StatusGlyphs {
    fn default() -> Self {
        Self {
            rec: "●".into(),
            play: "▶".into(),
            stop: "■".into(),
            eighths: ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"].map(String::from).to_vec(),
            ellipsis: "…".into(),
        }
    }
}

/// The time of the window with the keys, as `paw.time` and `paw.scope`
/// count it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct StatusTime {
    /// The song's beat of beat 0 of the window's time.
    #[serde(default)]
    pub origin: f64,
    /// The blocks that the window was entered through, from the song
    /// inwards: empty in the song.
    #[serde(default)]
    pub path: BlockPath,
    /// The bars of the song before the first bar of the scope.
    #[serde(default)]
    pub bar_offset: i64,
    /// The beats of the scope with time, in the window's beats.
    #[serde(default)]
    pub span: Option<(f64, f64)>,
    /// The window shows time: while the song stops, the transport and the
    /// clock show its cursor, else the playhead.
    #[serde(default)]
    pub cursor: bool,
}

/// The status row as Lua describes it.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct StatusRowIn {
    pub left: Vec<SegmentIn>,
    pub right: Vec<SegmentIn>,
    pub separators: Separators,
    pub glyphs: StatusGlyphs,
    #[serde(default)]
    pub time: StatusTime,
}

/// The two sides of a row of pieces, each with its separators.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Line {
    pub left: Vec<Piece>,
    pub right: Vec<Piece>,
}

/// The time of the window, as the bound values read it.
pub(crate) trait WindowTime {
    /// The window's beat of a beat of the song.
    fn local_beat(&self, song: f64) -> f64;
    /// The bar, the beat and the fraction of a beat of the window's map,
    /// at a beat of the window. Bars count from 0.
    fn bbt(&self, local: f64) -> (i64, u32, f64);
    /// The bar, the beat and the fraction of the song's map at a beat of
    /// the song.
    fn song_bbt(&self, song: f64) -> (i64, u32, f64);
    /// The seconds from the start of the song to a beat of the song.
    fn song_seconds(&self, song: f64) -> f64;
    /// The tempo of the window's map at a beat of the window.
    fn tempo(&self, local: f64) -> f64;
    /// The signature of the window's map at a beat of the window.
    fn signature(&self, local: f64) -> (u32, u32);
}

/// What moves by itself, read once for a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Moving {
    pub playing: bool,
    pub position: f64,
    pub counting: u32,
    pub take: Option<u32>,
    pub cpu: f32,
    pub xruns: u32,
    pub block: u32,
}

/// The load of the engine as the row shows it: an average over about a
/// second, which moves in steps of 2.5 %.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Load {
    average: f64,
    shown: f64,
    at: Option<f64>,
}

impl Load {
    /// The load to show at `now_ms`, with the engine's load `cpu` now.
    pub(crate) fn update(&mut self, cpu: f64, now_ms: f64) -> f64 {
        self.average = match self.at {
            Some(at) => self.average + (cpu - self.average) * (1.0 - (-(now_ms - at).max(0.0) / 1000.0).exp()),
            None => cpu,
        };
        self.at = Some(now_ms);
        if (self.average - self.shown).abs() > 0.025 {
            self.shown = (self.average * 40.0 + 0.5).floor() / 40.0;
        }
        self.shown
    }
}

/// What a bound value is formatted from.
pub(crate) struct Values<'a> {
    pub moving: Moving,
    pub time: &'a dyn WindowTime,
    pub frame: &'a StatusTime,
    pub glyphs: &'a StatusGlyphs,
    /// The load of the engine as the row shows it now.
    pub load: f64,
    pub cursor: &'a CursorShown,
    /// The keys that wait for the seat that draws, as the row shows them.
    pub keys: &'a str,
}

/// `bar.beat.hundredths`, bars from `bar + 1 - offset`.
fn place_text(prefix: &str, (bar, beat, fraction): (i64, u32, f64), offset: i64) -> String {
    let hundredths = (fraction * 100.0 + 0.5).floor().clamp(0.0, 99.0);
    format!("{prefix}{}.{}.{hundredths:02.0}", bar + 1 - offset, beat + 1)
}

/// The eighth of a full bar that the load `busy` (0 to 1) fills.
fn eighth_of(busy: f64) -> usize {
    (0..8u8).rev().find(|&eighth| f64::from(eighth) <= busy * 7.99).map_or(0, usize::from)
}

impl Values<'_> {
    /// The place that the transport and the clock show: the cursor of a
    /// window with time while the song stops, else the playhead.
    fn shown_beat(&self) -> f64 {
        if self.shows_cursor() { self.cursor.beat } else { self.moving.position }
    }

    /// The song stops, and the window with the keys shows time.
    fn shows_cursor(&self) -> bool {
        let m = &self.moving;
        self.frame.cursor && !m.playing && m.take.is_none() && m.counting == 0
    }

    /// The place of `song` (beats of the song), numbered as the ruler
    /// numbers it. In a scope with time, the scope's bars while the place
    /// is in it, else the song's with `@` before it.
    fn place(&self, song: f64) -> String {
        let here = self.time.local_beat(song);
        match self.frame.span {
            Some((from, to)) if here >= from - 1e-9 && here < to - 1e-9 => place_text("", self.time.bbt(here), self.frame.bar_offset),
            Some(_) => place_text("@", self.time.song_bbt(song), 0),
            None => place_text("", self.time.bbt(here), 0),
        }
    }

    /// The pieces of `bound` now: none when it has nothing to show.
    pub(crate) fn format(&self, bound: &Bound) -> Vec<Piece> {
        let m = &self.moving;
        let piece = |text: String, style: &str| (text, style.to_owned());
        match bound {
            Bound::Transport => {
                let state = match (m.take.is_some(), m.playing) {
                    (true, _) => piece(self.glyphs.rec.clone(), "StatusRec"),
                    (false, true) => piece(self.glyphs.play.clone(), "StatusPlay"),
                    (false, false) if self.shows_cursor() => piece("cur".into(), "StatusStop"),
                    (false, false) => piece(self.glyphs.stop.clone(), "StatusStop"),
                };
                if m.counting > 0 {
                    vec![state, piece(format!(" count {}", m.counting), "StatusRec")]
                } else {
                    vec![state, piece(format!(" {}", self.place(self.shown_beat())), "StatusTime")]
                }
            }
            Bound::Clock => {
                let seconds = self.time.song_seconds(self.shown_beat());
                vec![piece(format!("{}:{:04.1}", (seconds / 60.0).floor(), seconds % 60.0), "StatusDim")]
            }
            Bound::Tempo => {
                let here = self.time.local_beat(m.position);
                let (num, den) = self.time.signature(here);
                let bpm = (self.time.tempo(here) * 10.0 + 0.5).floor() / 10.0;
                vec![piece(format!("{bpm} bpm {num}/{den}"), "StatusLine")]
            }
            Bound::Cpu => {
                let busy = self.load.clamp(0.0, 1.0);
                let eighth = eighth_of(busy);
                let bar = self.glyphs.eighths.get(eighth).map_or("", String::as_str);
                let style = if busy > 0.8 {
                    "StatusError"
                } else if busy > 0.5 {
                    "StatusWarn"
                } else {
                    "StatusDim"
                };
                let mut out = vec![piece(format!("cpu {bar} {}%", (busy * 100.0 + 0.5).floor()), style)];
                if m.xruns > 0 {
                    out.push(piece(format!(" xrun {}", m.xruns), "StatusWarn"));
                }
                out
            }
            Bound::Engine { backend, rate, buffer } => {
                let block = if m.block > 0 { m.block } else { *buffer };
                let block = if block > 0 { format!(" {block}") } else { String::new() };
                vec![piece(format!("{backend} {}k{block}", rate / 1000.0), "StatusDim")]
            }
            Bound::Take => m.take.map(|take| vec![piece(format!("take {take}"), "StatusRec")]).unwrap_or_default(),
            Bound::Cursor => match &self.cursor.part {
                Some(part) => {
                    let clip = self.cursor.clip.as_ref().map_or(String::new(), |clip| format!("  {clip}"));
                    vec![piece(part.clone(), "StatusName"), piece(clip, "StatusDim")]
                }
                None => Vec::new(),
            },
            Bound::Keys if self.keys.is_empty() => Vec::new(),
            Bound::Keys => vec![piece(self.keys.to_owned(), "StatusOn")],
        }
    }
}

/// A segment with its text of now, ready to fit.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    pub rank: u32,
    pub pill: bool,
    pub name: bool,
    pub section: String,
    pub pieces: Vec<Piece>,
}

impl Shown {
    fn width(&self) -> i32 {
        self.pieces.iter().map(|(text, _)| text_width(text)).sum()
    }
}

/// The two sides of a row, fitted to a width.
pub(crate) struct Fit<'a> {
    pub separators: &'a Separators,
    pub ellipsis: &'a str,
}

impl Fit<'_> {
    /// The text between `prev` and `next`, and its highlight group.
    fn between(&self, prev: &Shown, next: &Shown) -> Piece {
        let glyph = if prev.section == next.section { &self.separators.component } else { &self.separators.section };
        if prev.pill || glyph.is_empty() {
            return (" ".into(), "StatusLine".into());
        }
        (format!(" {glyph} "), self.separators.style.clone())
    }

    fn total(&self, side: &[Shown]) -> i32 {
        let gaps: i32 = side.windows(2).map(|pair| text_width(&self.between(&pair[0], &pair[1]).0)).sum();
        side.iter().map(Shown::width).sum::<i32>() + gaps
    }

    fn need(&self, left: &[Shown], right: &[Shown]) -> i32 {
        self.total(left) + self.total(right) + 2
    }

    /// Fit both sides in `width`: the last piece of the segment with a
    /// name is cut first, to 8 columns at least; then the segment of the
    /// highest rank goes, the first of the left side before the right.
    pub(crate) fn fit(&self, mut left: Vec<Shown>, mut right: Vec<Shown>, width: i32) -> Line {
        if let Some(named) = right.iter().rposition(|s| s.name) {
            let over = self.need(&left, &right) - width;
            if over > 0
                && let Some((text, _)) = right[named].pieces.last_mut()
            {
                let have = text_width(text);
                let keep = (have - over).max(8);
                if keep < have {
                    *text = fit(text, keep, self.ellipsis);
                }
            }
        }
        while self.need(&left, &right) > width {
            let worst = |side: &[Shown]| side.iter().enumerate().filter(|(_, s)| s.rank > 0 && !s.name).fold(None, |best: Option<(usize, u32)>, (i, s)| match best {
                Some((_, rank)) if rank >= s.rank => best,
                _ => Some((i, s.rank)),
            });
            match (worst(&left), worst(&right)) {
                (Some((i, l)), Some((_, r))) if l >= r => left.remove(i),
                (_, Some((i, _))) => right.remove(i),
                (Some((i, _)), None) => left.remove(i),
                (None, None) => break,
            };
        }
        Line { left: self.pieces(&left), right: self.pieces(&right) }
    }

    fn pieces(&self, side: &[Shown]) -> Vec<Piece> {
        let mut out = Vec::new();
        for (i, segment) in side.iter().enumerate() {
            if i > 0 {
                out.push(self.between(&side[i - 1], segment));
            }
            out.extend(segment.pieces.iter().cloned());
        }
        out
    }
}

/// The status row that the kernel draws: the segments of the last
/// description, and the load as it shows.
#[derive(Debug, Default)]
pub(crate) struct StatusRow {
    left: Vec<Segment>,
    right: Vec<Segment>,
    separators: Separators,
    glyphs: StatusGlyphs,
    time: StatusTime,
    load: Load,
}

impl StatusRow {
    /// The row as Lua describes it now.
    pub(crate) fn set(&mut self, row: StatusRowIn) -> Result<(), SegmentError> {
        let checked = |side: Vec<SegmentIn>| side.into_iter().map(Segment::try_from).collect::<Result<Vec<_>, _>>();
        self.left = checked(row.left)?;
        self.right = checked(row.right)?;
        self.separators = row.separators;
        self.glyphs = row.glyphs;
        self.time = row.time;
        Ok(())
    }

    /// The time of the window that the row counts in.
    pub(crate) fn time(&self) -> &StatusTime {
        &self.time
    }

    /// The characters that the row draws with.
    pub(crate) fn glyphs(&self) -> &StatusGlyphs {
        &self.glyphs
    }

    /// The load to show at `now_ms`, with the engine's load `cpu`.
    pub(crate) fn load(&mut self, cpu: f64, now_ms: f64) -> f64 {
        self.load.update(cpu, now_ms)
    }

    fn segments_mut(&mut self) -> impl Iterator<Item = &mut Segment> {
        self.left.iter_mut().chain(self.right.iter_mut())
    }

    /// The numbers of the segments that Lua must give again at `now`.
    pub(crate) fn due(&self, now: ScheduleTime) -> Vec<u32> {
        self.left
            .iter()
            .chain(&self.right)
            .filter_map(|s| match &s.source {
                Source::Asked { id, every, asked, .. } if asked.is_none_or(|at| at + *every <= now) => Some(*id),
                _ => None,
            })
            .collect()
    }

    /// Lua gave the segment `id` again at `now`: its new pieces.
    pub(crate) fn answer(&mut self, id: u32, given: Vec<Piece>, now: ScheduleTime) {
        for segment in self.segments_mut() {
            if let Source::Asked { id: mine, pieces, asked, .. } = &mut segment.source
                && *mine == id
            {
                *pieces = given;
                *asked = Some(now);
                return;
            }
        }
    }

    /// The segments with their text of now.
    fn shown(side: &[Segment], values: &Values<'_>) -> Vec<Shown> {
        side.iter()
            .filter_map(|s| {
                let pieces = match &s.source {
                    Source::Text(pieces) | Source::Asked { pieces, .. } => pieces.clone(),
                    Source::Bound(bound) => values.format(bound),
                };
                (!pieces.is_empty()).then(|| Shown { rank: s.rank, pill: s.pill, name: s.name, section: s.section.clone(), pieces })
            })
            .collect()
    }

    /// The row in `width` columns, with the values of now.
    pub(crate) fn line(&self, width: i32, values: &Values<'_>) -> Line {
        let fit = Fit { separators: &self.separators, ellipsis: &self.glyphs.ellipsis };
        fit.fit(Self::shown(&self.left, values), Self::shown(&self.right, values), width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The song's map of 120 beats a minute in 4/4, from beat 0.
    struct Plain;

    impl WindowTime for Plain {
        fn local_beat(&self, song: f64) -> f64 {
            song
        }
        fn bbt(&self, local: f64) -> (i64, u32, f64) {
            self.song_bbt(local)
        }
        fn song_bbt(&self, song: f64) -> (i64, u32, f64) {
            let bar = (0..i32::MAX).find(|&bar| f64::from(bar + 1) * 4.0 > song).unwrap_or(0);
            let beat = (0..4u32).rev().find(|&beat| f64::from(beat) <= song - f64::from(bar) * 4.0).unwrap_or(0);
            (i64::from(bar), beat, song.fract())
        }
        fn song_seconds(&self, song: f64) -> f64 {
            song / 2.0
        }
        fn tempo(&self, _: f64) -> f64 {
            120.0
        }
        fn signature(&self, _: f64) -> (u32, u32) {
            (4, 4)
        }
    }

    fn text(pieces: &[Piece]) -> String {
        pieces.iter().map(|(t, _)| t.as_str()).collect()
    }

    fn values<'a>(moving: Moving, frame: &'a StatusTime, glyphs: &'a StatusGlyphs) -> Values<'a> {
        const NOWHERE: &CursorShown = &CursorShown { part: None, clip: None, beat: 112.0 };
        Values { moving, time: &Plain, frame, glyphs, load: 0.3, cursor: NOWHERE, keys: "" }
    }

    #[test]
    fn each_bound_value_reads_as_the_line_shows_it() {
        let glyphs = StatusGlyphs::default();
        let plain = StatusTime::default();
        let timed = StatusTime { cursor: true, ..StatusTime::default() };
        let scoped = StatusTime { bar_offset: 2, span: Some((8.0, 16.0)), ..StatusTime::default() };
        let playing = Moving { playing: true, position: 9.5, cpu: 0.3, block: 256, ..Moving::default() };
        let engine = Bound::Engine { backend: "null".into(), rate: 48_000.0, buffer: 512 };
        let stopped = Moving { playing: false, ..playing };
        let rows: [(&str, Moving, &StatusTime, Bound, &str); 13] = [
            ("stopped in a view with time: the cursor", stopped, &timed, Bound::Transport, "cur 29.1.00"),
            ("the clock of the cursor", stopped, &timed, Bound::Clock, "0:56.0"),
            ("stopped in a view with no time: the playhead", stopped, &plain, Bound::Transport, "■ 3.2.50"),
            ("the clock of the playhead", stopped, &plain, Bound::Clock, "0:04.8"),
            ("playing", playing, &plain, Bound::Transport, "▶ 3.2.50"),
            ("in a scope", playing, &scoped, Bound::Transport, "▶ 1.2.50"),
            ("out of the scope", Moving { position: 20.0, ..playing }, &scoped, Bound::Transport, "▶ @6.1.00"),
            ("counting in", Moving { counting: 3, ..playing }, &plain, Bound::Transport, "▶ count 3"),
            ("recording", Moving { take: Some(2), ..playing }, &plain, Bound::Transport, "● 3.2.50"),
            ("the clock", Moving { position: 130.0, ..playing }, &plain, Bound::Clock, "1:05.0"),
            ("the tempo", playing, &plain, Bound::Tempo, "120 bpm 4/4"),
            ("the load", playing, &plain, Bound::Cpu, "cpu ▃ 30%"),
            ("the engine", playing, &plain, engine, "null 48k 256"),
        ];
        for (what, moving, frame, bound, want) in rows {
            assert_eq!(text(&values(moving, frame, &glyphs).format(&bound)), want, "{what}");
        }
        assert!(values(playing, &plain, &glyphs).format(&Bound::Take).is_empty(), "no take: nothing to show");
    }

    #[test]
    fn the_keys_that_wait_show_as_they_are_typed_and_vanish_with_no_keys() {
        let frame = StatusTime::default();
        let glyphs = StatusGlyphs::default();
        let mut waiting = values(Moving::default(), &frame, &glyphs);
        assert!(waiting.format(&Bound::Keys).is_empty(), "no key waits: nothing to show");
        waiting.keys = "\"a2d3";
        assert_eq!(waiting.format(&Bound::Keys), vec![("\"a2d3".to_owned(), "StatusOn".to_owned())]);
    }

    fn shown(section: &str, text: &str, rank: u32) -> Shown {
        Shown { rank, pill: false, name: false, section: section.into(), pieces: vec![(text.into(), "StatusLine".into())] }
    }

    fn fit() -> Fit<'static> {
        static SEPARATORS: std::sync::LazyLock<Separators> =
            std::sync::LazyLock::new(|| Separators { section: "|".into(), component: "·".into(), style: "StatusSep".into() });
        Fit { separators: &SEPARATORS, ellipsis: "…" }
    }

    #[test]
    fn separators_differ_between_sections_and_after_a_pill() {
        let pill = Shown { pill: true, ..shown("a", " NORMAL ", 0) };
        let line = fit().fit(vec![pill, shown("c", "one", 3), shown("c", "two", 3), shown("x", "three", 3)], Vec::new(), 100);
        assert_eq!(text(&line.left), " NORMAL  one · two | three");
    }

    #[test]
    fn a_row_too_long_drops_the_highest_rank_first_and_never_rank_0() {
        let left = vec![shown("a", "mode", 0), shown("c", "late", 9), shown("c", "early", 1)];
        let right = vec![shown("x", "cpu", 6)];
        let line = fit().fit(left, right, 16);
        assert_eq!((text(&line.left), text(&line.right)), ("mode | early".into(), String::new()));
        let line = fit().fit(vec![shown("a", "mode", 0)], Vec::new(), 2);
        assert_eq!(text(&line.left), "mode", "a rank of 0 stays when nothing else can go");
    }

    #[test]
    fn the_name_is_cut_before_a_segment_goes() {
        let name = Shown { name: true, ..shown("z", "a-very-long-project-name", 1) };
        let line = fit().fit(vec![shown("a", "mode", 0)], vec![shown("x", "cpu", 6), name], 30);
        assert_eq!(text(&line.right), "cpu | a-very-long-proje…");
    }

    #[test]
    fn a_segment_that_lua_gives_again_is_due_after_its_interval() {
        let mut row = StatusRow::default();
        let asked = SegmentIn { rank: 3, pill: false, name: false, section: "c".into(), pieces: Vec::new(), bind: None, every: Some(250.0), id: Some(7) };
        let input = StatusRowIn { left: vec![asked], right: Vec::new(), separators: Separators::default(), glyphs: StatusGlyphs::default(), time: StatusTime::default() };
        row.set(input).unwrap();
        let at = |ms| ScheduleTime::from_start(Duration::from_millis(ms));
        assert_eq!(row.due(at(0)), [7], "never given yet");
        row.answer(7, vec![("busy".into(), "StatusLine".into())], at(0));
        assert!(row.due(at(249)).is_empty());
        assert_eq!(row.due(at(250)), [7]);
    }

    #[test]
    fn a_segment_that_is_not_possible_is_refused() {
        let blank = SegmentIn { rank: 0, pill: false, name: false, section: "c".into(), pieces: Vec::new(), bind: None, every: None, id: None };
        let asked = |every| SegmentIn { every: Some(every), id: Some(1), ..blank.clone() };
        let rows = [
            (
                SegmentIn { pieces: vec![("x".into(), "S".into())], bind: Some(Bound::Clock), ..blank.clone() },
                SegmentError::BoundWithPieces("c".into()),
            ),
            (SegmentIn { every: Some(250.0), ..blank.clone() }, SegmentError::EveryWithoutId("c".into())),
            (asked(f64::INFINITY), SegmentError::Interval("c".into(), f64::INFINITY)),
            (asked(1e300), SegmentError::Interval("c".into(), 1e300)),
            (asked(0.0), SegmentError::Interval("c".into(), 0.0)),
            (asked(-5.0), SegmentError::Interval("c".into(), -5.0)),
        ];
        for (segment, error) in rows {
            let what = format!("{segment:?}");
            assert_eq!(Segment::try_from(segment), Err(error), "{what}");
        }
    }

    #[test]
    fn the_load_moves_in_steps_toward_the_engine_load() {
        let mut load = Load::default();
        assert!((load.update(0.5, 0.0) - 0.5).abs() < 1e-9, "the first load shows as it is");
        assert!((load.update(0.51, 10.0) - 0.5).abs() < 1e-9, "a small move does not show");
        assert!(load.update(1.0, 5000.0) > 0.95, "a second later the load shows");
    }
}
