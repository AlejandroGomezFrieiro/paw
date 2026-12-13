//! A clip on the row of a part, as the role `clip` of
//! `runtime/lua/paw/roles/arrange.tl` draws it with the looks of
//! `runtime/lua/paw/views/clip_looks.tl`: its name row with its label,
//! its marks and its edges, and under it its notes as a small piano roll
//! or its waveform. Each step keeps the order of writes of the Lua code,
//! so that the cells are the same.

use paw_scene::cells::{Rect, fit, text_width};

use super::canvas::{Area, Canvas};
use super::time::cell;
use super::{Look, wave};

/// The fewest columns of the label that the mark of its takes leaves.
const LABEL_ROOM: i32 = 4;

/// A beat this close to another is the same beat (`EPS` of `stretch.lua`).
pub(super) const EPS: f64 = 1e-9;

/// What the body of a clip shows under its name row.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Content {
    Nothing,
    /// The rows of its small piano roll, from the second row of the box.
    Notes(Vec<String>),
    /// Its waveform: a lowest, a highest and a mean sample for each half
    /// column of the box.
    Wave(Vec<[f32; 3]>),
}

/// A clip as the row shows it: its box of cells, and what the cells show.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ClipBox {
    /// The first column of its box in the row, and its columns.
    pub x: i32,
    pub w: i32,
    /// How far into its first column the clip begins, from 0 up to 1.
    pub phase: f64,
    /// The columns of a beat.
    pub zoom: f64,
    pub label: String,
    /// Which of its takes plays, as `2/4`.
    pub mark: Option<String>,
    /// The highlight groups of its name row and of its body.
    pub title_group: String,
    pub body_group: String,
    /// Beats from its start where each repeat of its loop begins.
    pub repeats: Vec<f64>,
    /// Beats from its start of each warp marker.
    pub warps: Vec<f64>,
    /// Beats from its start where it plays sound that its recording lost:
    /// a start and an end.
    pub lost: Vec<(f64, f64)>,
    /// The height of the controller that moves most, in each column from
    /// its first: none before the first move.
    pub moves: Vec<Option<f64>>,
    /// Beats from its start where the scope of the window cuts it.
    pub cut_in: Option<f64>,
    pub cut_out: Option<f64>,
    pub content: Content,
    /// A block of a subproject: a frame around all of it.
    pub frame: bool,
}

/// A whitespace character of a Lua pattern (`%s`).
fn lua_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r')
}

/// What the name row says in `room` columns: the label and the mark of
/// its takes (`riff ‹2/4›`), or where both do not fit the take that plays
/// (`rif…‹2›`), or the label alone where the mark leaves it too few columns.
fn title(label: &str, mark: Option<&str>, room: i32, ellipsis: &str) -> String {
    let Some(mark) = mark else {
        return label.to_owned();
    };
    let full = format!("{label} ‹{mark}›");
    if text_width(&full) <= room {
        return full;
    }
    let short = format!("‹{}›", mark.split('/').next().unwrap_or_default());
    let left = room - text_width(&short);
    if left < text_width(label).min(LABEL_ROOM) {
        return label.to_owned();
    }
    let fitted = fit(label, left, ellipsis);
    let cut = fitted.trim_end_matches(lua_space);
    let gap = if text_width(cut) < left { " " } else { "" };
    format!("{cut}{gap}{short}")
}

impl ClipBox {
    /// The column of the place `at` beats into the clip.
    fn into(&self, at: f64) -> i32 {
        cell(self.phase + at * self.zoom)
    }

    /// Draw the clip on `canvas`, in the area of its row.
    pub(super) fn paint(&self, canvas: &mut Canvas, row: Area, look: &Look) {
        let (w, h) = (self.w, row.clip.h);
        let mut area = row.sub(self.x, 0, w, h);
        if self.cut_in.is_some() || self.cut_out.is_some() {
            area = area.cut(self.cut_in.map_or(0, |at| self.into(at)), self.cut_out.map_or(w, |at| self.into(at)));
        }
        canvas.fill(area, 0, 0, w, 1, &self.title_group);
        if h >= 2 {
            canvas.fill(area, 0, 1, w, h - 1, &self.body_group);
            self.body(canvas, area, look, h);
        }
        self.lost_marks(canvas, area, h);
        let x0 = i32::from(w > 2);
        let text = title(&self.label, self.mark.as_deref(), w - x0, &look.ellipsis);
        canvas.text(area, x0, 0, &text, None);
        let free = x0 + text_width(&text);
        let framed = self.frame && w > 2;
        if framed && free + 1 < w - 1 {
            canvas.paint(area, Rect { x: free + 1, y: 0, w: w - 1 - (free + 1), h: 1 }, look.frame.across.chars().next(), "ClipEdge");
        }
        self.marks(canvas, area, look, free);
        canvas.paint(area, Rect { x: 0, y: 0, w: 1, h: 1 }, look.clip_start.chars().next(), "ClipEdge");
        if framed {
            Self::frame(canvas, area, look, w, h);
        }
        self.cuts(canvas, area, look);
    }

    /// The frame of a block of a subproject: its corners on the name row,
    /// and its edges down the body in its first and its last columns.
    fn frame(canvas: &mut Canvas, area: Area, look: &Look, w: i32, h: i32) {
        canvas.text(area, 0, 0, &look.frame.top_left, "ClipEdge");
        canvas.text(area, w - 1, 0, &look.frame.top_right, "ClipEdge");
        if h >= 2 {
            let down = look.frame.down.chars().next();
            for x in [0, w - 1] {
                canvas.paint(area, Rect { x, y: 1, w: 1, h: h - 1 }, down, "ClipEdge");
            }
        }
    }

    fn body(&self, canvas: &mut Canvas, area: Area, look: &Look, h: i32) {
        match &self.content {
            Content::Nothing => {}
            Content::Notes(rows) => {
                for (y, text) in (1..).zip(rows) {
                    canvas.text(area, 0, y, text, None);
                }
            }
            Content::Wave(peaks) => {
                let body = area.sub(0, 1, self.w, h - 1);
                for (y, line) in (0..).zip(wave::cells(peaks, h - 1, look)) {
                    for (x, (glyph, group)) in (0..).zip(line) {
                        canvas.text(body, x, y, glyph, group);
                    }
                }
            }
        }
    }

    /// The curve of the moves after the label, a notch at each repeat
    /// and a mark at each warp marker, on the name row.
    #[expect(clippy::cast_possible_truncation, reason = "an eighth from 1 to 8")]
    fn marks(&self, canvas: &mut Canvas, area: Area, look: &Look, free: i32) {
        for x in free + 1..self.w {
            if let Some(Some(height)) = usize::try_from(x).ok().and_then(|x| self.moves.get(x)) {
                let eighth = (height * 8.0 + 0.5).clamp(1.0, 8.0).floor() as i32;
                canvas.text(area, x, 0, look.eighth(eighth), None);
            }
        }
        for at in &self.repeats {
            let x = self.into(*at);
            if x >= free && x < self.w {
                canvas.paint(area, Rect { x, y: 0, w: 1, h: 1 }, look.step.chars().next(), "ClipEdge");
            }
        }
        for at in &self.warps {
            let x = self.into(*at);
            if x > 0 && x < self.w {
                canvas.paint(area, Rect { x, y: 0, w: 1, h: 1 }, look.tick.chars().next(), "ClipWarp");
            }
        }
    }

    /// A `!` in each column where the clip plays sound that its recording
    /// lost, on the first row of its body (on its name row when it has no
    /// body), so that the mark does not need its colour to be seen.
    fn lost_marks(&self, canvas: &mut Canvas, area: Area, h: i32) {
        let y = i32::from(h >= 2);
        for &(from, to) in &self.lost {
            let first = self.into(from).max(0);
            let after = self.into(to).max(first + 1).min(self.w);
            if first < after {
                canvas.paint(area, Rect { x: first, y, w: after - first, h: 1 }, Some('!'), "ClipLost");
            }
        }
    }

    /// Where the scope cuts the clip: `‹` and its title after the cut at
    /// its start, `›` before the cut at its end.
    fn cuts(&self, canvas: &mut Canvas, area: Area, look: &Look) {
        if let Some(at) = self.cut_in {
            let x = self.into(at);
            if x >= 0 && x < self.w {
                canvas.text(area, x, 0, "‹", "ClipEdge");
                let room = (self.w - x - 2).max(0);
                if room > 0 {
                    let text = fit(&title(&self.label, self.mark.as_deref(), room, &look.ellipsis), room, &look.ellipsis);
                    canvas.text(area, x + 1, 0, &text, self.title_group.as_str());
                }
            }
        }
        if let Some(at) = self.cut_out {
            let x = self.into(at) - 1;
            if x >= 0 && x < self.w {
                canvas.text(area, x, 0, "›", "ClipEdge");
            }
        }
    }
}

/// Floored modulo, as Lua's `%`.
fn modulo(a: f64, b: f64) -> f64 {
    a - (a / b).floor() * b
}

/// A loop of a clip: the beat from its start where its repeated stretch
/// begins, and the beats of the stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Repeat {
    pub start: f64,
    pub length: f64,
}

/// Where the repeats of a clip `length` beats long begin, from its start,
/// past the first (`paw.stretch.repeats`). A third copy of the rule, with
/// the engine's and Lua's, kept to draw the cells that Lua draws: the
/// copies merge when the Lua render goes.
pub(super) fn repeats(repeat: Option<Repeat>, length: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let Some(Repeat { start, length: period }) = repeat.filter(|r| r.length > EPS) else {
        return out;
    };
    let mut at = modulo(start, period);
    if at < EPS {
        at = period;
    }
    while at < length - EPS && out.len() < 256 {
        out.push(at);
        at += period;
    }
    out
}

/// Something at a time of a clip: a note with its pitch, or a move with its
/// height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Timed {
    pub start: f64,
    pub length: f64,
    pub value: f64,
}

/// `items` as the clip plays them, from its start (`paw.stretch.sounding`):
/// a looped clip plays those of its repeated stretch again and again, each
/// cut at the end of its repeat. A third copy, as `repeats` is.
pub(super) fn sounding(items: Vec<Timed>, repeat: Option<Repeat>, length: f64) -> Vec<Timed> {
    let Some(Repeat { start: from, length: period }) = repeat.filter(|r| r.length > EPS) else {
        return items;
    };
    let mut out = Vec::new();
    let base = modulo(from, period);
    let mut base = if base > EPS { base - period } else { 0.0 };
    while base < length - EPS {
        for item in items.iter().filter(|item| item.start >= from - EPS && item.start < from + period - EPS) {
            let at = base + item.start - from;
            if at >= -EPS && at < length - EPS {
                out.push(Timed { start: at, length: item.length.min(base + period - at), value: item.value });
            }
        }
        base += period;
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// The columns of a clip `length` beats long, at least one.
pub(super) fn columns(phase: f64, zoom: f64, length: f64) -> i32 {
    cell(phase + length * zoom).max(1)
}

/// The height of `moves` (sorted by their start) in the middle of each
/// column of a clip.
pub(super) fn heights(moves: &[Timed], phase: f64, zoom: f64, length: f64) -> Vec<Option<f64>> {
    let mut after = moves.iter().peekable();
    let mut height = None;
    (0..columns(phase, zoom, length))
        .map(|x| {
            let middle = (f64::from(x) + 0.5 - phase) / zoom;
            while let Some(next) = after.next_if(|m| m.start <= middle) {
                height = Some(next.value);
            }
            height
        })
        .collect()
}

/// The levels that sound in each column of a small piano roll, a bit
/// each.
struct Lit {
    bits: Vec<u64>,
    /// The words of a column.
    words: usize,
    levels: i32,
}

impl Lit {
    fn new(columns: usize, levels: i32) -> Self {
        let words = usize::try_from(levels).unwrap_or(0).div_ceil(64);
        Lit { bits: vec![0; columns * words], words, levels }
    }

    /// The word and the bit of `level` in the column `col`, none out of
    /// the roll.
    fn at(&self, col: i32, level: i32) -> Option<(usize, u64)> {
        if !(0..self.levels).contains(&level) {
            return None;
        }
        let (col, level) = (usize::try_from(col).ok()?, usize::try_from(level).ok()?);
        let word = col * self.words + level / 64;
        (word < self.bits.len()).then_some((word, 1 << (level % 64)))
    }

    fn set(&mut self, col: i32, level: i32) {
        if let Some((word, bit)) = self.at(col, level) {
            self.bits[word] |= bit;
        }
    }

    fn get(&self, col: i32, level: i32) -> bool {
        self.at(col, level).is_some_and(|(word, bit)| self.bits[word] & bit != 0)
    }
}

/// Notes (`value` their pitch) as a small piano roll of `rows` rows of
/// `width` columns, two pitches a row (`paw.draw.miniroll`).
#[expect(clippy::cast_possible_truncation, reason = "a level of a few rows")]
pub(super) fn miniroll(notes: &[Timed], width: i32, rows: i32, phase: f64, zoom: f64, look: &Look) -> Vec<String> {
    let (mut low, mut high) = (127.0_f64, 0.0_f64);
    for note in notes {
        (low, high) = (low.min(note.value), high.max(note.value));
    }
    let levels = rows * 2;
    let lone = high <= low;
    let mut span = (high - low + 1.0).max(1.0);
    if span > 1.0 && span < 12.0 {
        low -= ((12.0 - span) / 2.0).floor();
        span = 12.0;
    }
    let width_n = usize::try_from(width).unwrap_or(0);
    let mut lit = Lit::new(width_n, levels);
    for note in notes {
        let first = cell(phase + note.start * zoom);
        let c0 = first.max(0);
        let c1 = (width - 1).min(first.max(cell(phase + (note.start + note.length) * zoom) - 1));
        let level = if lone { levels / 2 } else { ((note.value - low) / span * f64::from(levels)).floor() as i32 };
        for col in c0..=c0.max(c1) {
            lit.set(col, level);
        }
    }
    (0..rows)
        .map(|row| {
            let (upper, lower) = (levels - 1 - 2 * row, levels - 2 - 2 * row);
            (0..width)
                .map(|col| match (lit.get(col, upper), lit.get(col, lower)) {
                    (true, true) => look.full.as_str(),
                    (true, false) => look.upper.as_str(),
                    (false, true) => look.lower.as_str(),
                    (false, false) => " ",
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_gives_room_to_the_label_before_the_mark_of_its_takes() {
        let rows = [
            ("riff", Some("2/4"), 20, "riff ‹2/4›"),
            ("riff", Some("2/4"), 8, "riff ‹2›"),
            ("a long name", Some("2/4"), 9, "a lon…‹2›"),
            ("a long name", Some("2/4"), 6, "a long name"),
            ("riff", None, 2, "riff"),
        ];
        for (label, mark, room, want) in rows {
            assert_eq!(title(label, mark, room, "…"), want, "{label:?} in {room} columns");
        }
    }
}
