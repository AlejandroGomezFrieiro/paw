//! The built-in actions that the kernel runs for a key with no call into
//! Lua: the motions of the cursor over the rows of parts and over the
//! clips of a part, the walks of the jump list, the scroll by bars, the
//! zoom of the arrange view and the start of visual mode. Each does what its command in
//! runtime/lua/paw/defaults does, over the rows of the row map of the
//! window ([`RowMap`]).

use super::boxes::BoxAction;
use super::roll::RollMotion;
use crate::model::{Id, Project};
use crate::rows::{Row, RowKind, RowMap};
use crate::view_state::{Cursor, GrowShape, beat_of, tick_of};

/// A built-in action, by the line of its command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    /// `cursor.down`: the next row of parts, or the master after the last.
    Down,
    /// `cursor.up`: the row before.
    Up,
    /// `cursor.first_part`: the first part of the scope, or part N.
    FirstPart,
    /// `cursor.last_part`: the last part of the scope, or part N.
    LastPart,
    /// `cursor.next_clip`: the start of the next clip of the part, or the
    /// end of its last clip.
    NextClip,
    /// `cursor.prev_clip`: the start of the clip under the cursor, or of
    /// the one before, or the start of the song.
    PrevClip,
    /// `jump.back`: the place on the jump list before, or N places back.
    JumpBack,
    /// `jump.forward`: the place on the jump list after, or N places on.
    JumpForward,
    /// `scroll by=B`: the arrange view `B` bars later (earlier when
    /// negative), N times, with the cursor where it is.
    Scroll { bars: f64 },
    /// `zoom by=F`: `F` times the columns of each beat of the arrange view.
    Zoom { by: f64 },
    /// `visual`, `visual line`, `visual block`: start visual mode with a
    /// range of this shape at the cursor, or give the range that grows
    /// this shape, or stop visual mode when the range has it already.
    Visual { shape: GrowShape },
    /// A motion of the piano roll (`super::roll`).
    Roll(RollMotion),
    /// An action over the boxes of a surface (`super::boxes`).
    Box(BoxAction),
    /// A motion of a text buffer (`crate::textbuf::motion`).
    Text(crate::textbuf::motion::Motion),
    /// A motion of the mixer: along a strip or to the next column.
    Mixer(MixerMotion),
}

/// A motion of the mixer, by the line of its command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MixerMotion {
    /// `mixer.down`: the next row of the strip.
    Down,
    /// `mixer.up`: the row of the strip above.
    Up,
    /// `mixer.right`: the next column, as `cursor.down`.
    Right,
    /// `mixer.left`: the column before, as `cursor.up`.
    Left,
}

/// The rows that a motion moves over: those of the row map of the
/// window, with the lane rows (`lanes`, a move of its own in normal mode)
/// or only the parts (after an operator, in visual mode). With `stops`, a
/// closed block is one row (not after an operator, which acts on parts).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Over<'a> {
    pub map: &'a RowMap,
    pub lanes: bool,
    pub stops: bool,
    /// The master that a move down from the last row reaches: the
    /// `master` of the map in the arrange view, the master strip in the
    /// mixer, none where the view does not draw it.
    pub master: Option<Id>,
}

/// Where an action put the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Moved {
    pub cursor: Cursor,
}

impl Action {
    /// Whether the action only scrolls or zooms the time of the view.
    pub(crate) fn scrolls_only(&self) -> bool {
        matches!(self, Self::Scroll { .. } | Self::Zoom { .. })
    }

    /// Whether the action only moves the cursor: of the arrange view, or of
    /// the piano roll.
    pub(crate) fn moves_cursor_only(&self) -> bool {
        matches!(self, Self::Down | Self::Up | Self::FirstPart | Self::LastPart | Self::NextClip | Self::PrevClip | Self::Roll(_) | Self::Mixer(_))
    }

    /// The action of the command line `line`, if the kernel has it.
    pub(crate) fn named(line: &str) -> Option<Self> {
        if line.starts_with("box.") || line.starts_with("surface.") {
            return BoxAction::named(line).map(Self::Box);
        }
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let arg = words.next();
        if words.next().is_some() {
            return None;
        }
        Some(match (name, arg) {
            ("scroll", Some(arg)) => Self::Scroll { bars: by(arg)? },
            ("zoom", Some(arg)) => Self::Zoom { by: by(arg).filter(|&by| by > 0.0)? },
            ("visual", None) => Self::Visual { shape: GrowShape::Time },
            ("visual", Some("line")) => Self::Visual { shape: GrowShape::Rows },
            ("visual", Some("block")) => Self::Visual { shape: GrowShape::Rectangle },
            (_, Some(_)) => return None,
            (name, None) => Self::plain(name)?,
        })
    }

    /// The action of the command `name` with no argument, if the kernel
    /// has it.
    fn plain(name: &str) -> Option<Self> {
        Some(match name {
            "cursor.down" => Self::Down,
            "cursor.up" => Self::Up,
            "cursor.first_part" => Self::FirstPart,
            "cursor.last_part" => Self::LastPart,
            "cursor.next_clip" => Self::NextClip,
            "cursor.prev_clip" => Self::PrevClip,
            "jump.back" => Self::JumpBack,
            "jump.forward" => Self::JumpForward,
            "mixer.down" => Self::Mixer(MixerMotion::Down),
            "mixer.up" => Self::Mixer(MixerMotion::Up),
            "mixer.right" => Self::Mixer(MixerMotion::Right),
            "mixer.left" => Self::Mixer(MixerMotion::Left),
            _ => {
                return RollMotion::plain(name)
                    .map(Self::Roll)
                    .or_else(|| crate::textbuf::motion::Motion::named(name).map(Self::Text));
            }
        })
    }

    /// The places that a walk of the jump list goes `count` times (once
    /// with no count): back when positive, forward when negative. None for
    /// an action that is no walk of the jump list.
    pub(crate) fn jump_steps(self, count: Option<u32>) -> Option<i64> {
        let n = i64::from(count.unwrap_or(1));
        match self {
            Self::JumpBack => Some(n),
            Self::JumpForward => Some(-n),
            _ => None,
        }
    }

    /// Run the motion `count` times (once with no count) from `cursor`,
    /// over the rows of `rows`. None when the action cannot run in the
    /// kernel: Lua then runs its command. A walk of the jump list
    /// ([`Action::jump_steps`]), a scroll, a zoom and the start of visual
    /// mode are no motion of the cursor.
    pub(crate) fn run(self, count: Option<u32>, cursor: Cursor, rows: Over<'_>, project: &Project) -> Option<Moved> {
        let mut at = Cursor { part: Some(part_of(cursor, project)?), ..cursor };
        let n = i64::from(count.unwrap_or(1));
        let map = rows.map;
        match self {
            Self::Down => move_part(&mut at, n, rows)?,
            Self::Up => move_part(&mut at, -n, rows)?,
            Self::FirstPart => to_nth(&mut at, count.map_or(1, i64::from), &map.scope_parts),
            Self::LastPart => to_nth(&mut at, count.map_or(i64::MAX, i64::from), &map.scope_parts),
            Self::NextClip => {
                let mut list = edges(project, map, at.part?, Edge::Start)?;
                list.extend(edges(project, map, at.part?, Edge::End)?.last());
                if let Some(to) = object(&list, Direction::Later, n, at.tick) {
                    place_tick(&mut at, to, map);
                }
            }
            Self::PrevClip => {
                let mut list = edges(project, map, at.part?, Edge::Start)?;
                list.push(0);
                if let Some(to) = object(&list, Direction::Earlier, n, at.tick) {
                    place_tick(&mut at, to, map);
                }
            }
            Self::JumpBack | Self::JumpForward | Self::Scroll { .. } | Self::Zoom { .. } | Self::Visual { .. } | Self::Roll(_) | Self::Box(_) | Self::Mixer(_) | Self::Text(_) => return None,
        }
        Some(Moved { cursor: at })
    }
}

/// The number of the argument `by=N`, when it is finite.
fn by(arg: &str) -> Option<f64> {
    arg.strip_prefix("by=")?.parse::<f64>().ok().filter(|by| by.is_finite())
}

/// The part that the cursor is on: its own part when it exists, else the
/// first part of the song (`paw.cursor.part_id`). None with no part.
pub(crate) fn part_of(cursor: Cursor, project: &Project) -> Option<Id> {
    cursor.part.filter(|&id| project.part(id).is_some()).or_else(|| project.place_parts(None).next().map(|part| part.id()))
}

/// Put the cursor on `part`, on the row of the part itself.
pub(crate) fn set_part(at: &mut Cursor, part: Id) {
    *at = Cursor { part: Some(part), lane: None, take: None, source: None, ..*at };
}

/// Put the cursor at the tick `to`, and ask for it (`paw.cursor.set_tick`
/// with no bound and no fold).
pub(crate) fn set_tick(at: &mut Cursor, to: i64) {
    at.tick = to.max(0);
    at.want = to;
}

/// The tick `to`, no earlier than 0 and inside the scope of the window
/// (`paw.timegrid.bounds`).
fn bounded(to: i64, map: &RowMap) -> i64 {
    let to = to.max(0);
    map.scope.map_or(to, |(from, end)| to.max(tick_of(from)).min(tick_of(end)))
}

/// The tick where the cursor goes from its tick to the tick `to`: over a
/// closed fold of time or a closed block of its part as one step.
fn placed(at: &Cursor, to: i64, map: &RowMap) -> i64 {
    if !map.folds_time() {
        return to;
    }
    tick_of(map.over(at.part, beat_of(at.tick), beat_of(to)))
}

/// Put the cursor at the tick `to` as `paw.cursor.set_tick` does: inside
/// the scope, and over a fold as one step. The tick asked for is `to`, or
/// where the cursor lands when a fold moved it.
fn place_tick(at: &mut Cursor, to: i64, map: &RowMap) {
    let bounded = bounded(to, map);
    let tick = placed(at, bounded, map);
    at.want = if tick == bounded { to } else { tick };
    at.tick = tick;
}

/// Whether the cursor is on the row `row`: its part, and the lane, the
/// take lane or the clip lane of the row.
pub(super) fn on_row(at: &Cursor, row: &Row) -> bool {
    let kind = match (at.lane, at.take, at.source) {
        (Some(lane), _, _) => RowKind::Lane { lane },
        (None, Some(n), _) => RowKind::Take { n },
        (None, None, Some(lane)) => RowKind::Source { lane },
        (None, None, None) => RowKind::Part,
    };
    at.part == Some(row.part) && kind == row.kind
}

/// Put the cursor on the row `row`.
fn set_row(at: &mut Cursor, row: Row) {
    set_part(at, row.part);
    match row.kind {
        RowKind::Part => {}
        RowKind::Source { lane } => at.source = Some(lane),
        RowKind::Take { n } => at.take = Some(n),
        RowKind::Lane { lane } => at.lane = Some(lane),
    }
}

/// The rows that a move by rows stops on: a row that a closed block
/// stands for, once in place of the rows of its parts and their lanes.
fn stops(lines: &[Row], stop: impl Fn(Id) -> Option<Id>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::with_capacity(lines.len());
    for &line in lines {
        match stop(line.part) {
            None => out.push(line),
            Some(part) if out.last() != Some(&Row { part, kind: RowKind::Part }) => out.push(Row { part, kind: RowKind::Part }),
            Some(_) => {}
        }
    }
    out
}

impl Over<'_> {
    /// Whether the lane rows count: a move of its own asks for them and
    /// the map has some.
    fn counts_lanes(&self) -> bool {
        self.lanes && self.map.rows.len() > self.map.parts.len()
    }

    /// The part whose row stands for `part` at the beat `beat`, when a
    /// closed block is one row.
    fn stop(&self, part: Id, beat: f64) -> Option<Id> {
        if self.stops { self.map.stop(part, beat) } else { None }
    }

    /// The rows that a move by rows at the beat `beat` stops on, in order.
    fn lines(&self, beat: f64) -> Vec<Row> {
        let map = self.map;
        let lines: Vec<Row> = if self.counts_lanes() { map.rows.clone() } else { map.parts.iter().map(|&part| Row { part, kind: RowKind::Part }).collect() };
        if self.stops && !map.blocks.is_empty() { stops(&lines, |part| self.stop(part, beat)) } else { lines }
    }
}

/// Put the cursor at the tick that the last move of time asked for, as a
/// bound of the row before can have kept it from it (Vim's `curswant`).
fn want_back(at: &mut Cursor, map: &RowMap) {
    if at.want != at.tick {
        at.tick = placed(at, bounded(at.want, map), map);
    }
}

/// `paw.cursor.move_part`: `delta` rows down, onto the master after the
/// last row when the window gives the master a row. The lane rows count
/// when `rows` says so and the map has some. A closed block at the
/// cursor's beat is one row. Then the tick that the last move of time
/// asked for. None when the cursor is on no row.
fn move_part(at: &mut Cursor, delta: i64, rows: Over<'_>) -> Option<()> {
    let map = rows.map;
    let beat = beat_of(at.tick);
    let lines = rows.lines(beat);
    if lines.is_empty() {
        return Some(());
    }
    let count = i64::try_from(lines.len()).ok()?;
    let here = at.part?;
    let row = if rows.master == Some(here) {
        count + 1
    } else {
        let mut on = *at;
        if !rows.counts_lanes() {
            set_part(&mut on, here);
        }
        if let Some(part) = rows.stop(here, beat) {
            set_part(&mut on, part);
        }
        i64::try_from(lines.iter().position(|row| on_row(&on, row))?).ok()? + 1
    };
    let to = row.saturating_add(delta);
    let index = usize::try_from(to.clamp(1, count) - 1).ok()?;
    match rows.master {
        Some(master) if to > count => set_part(at, master),
        _ => set_row(at, lines[index]),
    }
    want_back(at, map);
    Some(())
}

/// Move the cursor from the master to the row nearest to it, the last
/// row, where `k` from the master goes: the window of `rows` gives the
/// master no row. The cursor stays when the window has no row.
pub(crate) fn off_master(at: &mut Cursor, rows: Over<'_>) {
    let Some(&last) = rows.lines(beat_of(at.tick)).last() else { return };
    set_row(at, last);
    want_back(at, rows.map);
}

/// The part number `n` of `parts`, from 1, within the list.
fn to_nth(at: &mut Cursor, n: i64, parts: &[Id]) {
    let Ok(len) = i64::try_from(parts.len()) else { return };
    if len == 0 {
        return;
    }
    let index = usize::try_from(n.clamp(1, len) - 1).unwrap_or(0);
    set_part(at, parts[index]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Start,
    End,
}

/// Where the clips of `part` start or end, in ticks, in order, where
/// the window shows them: for a part open in place, the pieces of its
/// clips in each block, later by the shift of the block.
fn edges(project: &Project, map: &RowMap, part: Id, edge: Edge) -> Option<Vec<i64>> {
    let clips = &project.part(part)?.clips;
    let spans = clips.iter().map(|clip| (clip.start, clip.start + clip.length));
    let blocks: Vec<_> = map.places.iter().filter(|place| place.part == part).collect();
    let shown: Vec<(f64, f64)> = if blocks.is_empty() {
        spans.collect()
    } else {
        blocks
            .iter()
            .flat_map(|block| spans.clone().map(|(start, end)| ((start + block.shift).max(block.from), (end + block.shift).min(block.to))))
            .filter(|(start, end)| start < end)
            .collect()
    };
    let mut ticks: Vec<i64> = shown.into_iter().map(|(start, end)| tick_of(if edge == Edge::End { end } else { start })).collect();
    ticks.sort_unstable();
    Some(ticks)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Later,
    Earlier,
}

/// The place `count` places away from `from` among `list`, or as far as
/// the list goes; None when no place is in that direction
/// (`paw.motion.object`).
fn object(list: &[i64], direction: Direction, count: i64, from: i64) -> Option<i64> {
    let mut sorted = list.to_vec();
    sorted.sort_unstable();
    let mut at = from;
    let mut found = None;
    for _ in 0..count {
        let next = match direction {
            Direction::Later => sorted.iter().copied().find(|&tick| tick > at),
            Direction::Earlier => sorted.iter().rev().copied().find(|&tick| tick < at),
        };
        let Some(tick) = next else { break };
        at = tick;
        found = Some(tick);
    }
    found
}
