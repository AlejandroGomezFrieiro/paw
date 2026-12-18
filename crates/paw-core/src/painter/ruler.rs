//! The compositor of the ruler of a time view (ADR 0041, ADR 0044, ADR
//! 0161). Lua gives the marks of the rows and the
//! namespaces of Lua, each on its line of the ruler. The kernel makes the
//! marks of the rows `bars` and `beats` itself (`bars.rs`), puts each mark
//! in the column of its time, places the signs and the labels of each line,
//! and gives the cells as fills and texts.

mod bars;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::HashMap;

use paw_scene::cells::{fit, text_width};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::time::TimeAxis;

use crate::cast;

pub(crate) use bars::{BarsRow, BeatsRow, Clock};

/// How near a beat can be to the end of the scope and still be at it.
const NEAR: f64 = 1e-9;

/// A mark of the ruler (`contracts.RulerMark`): a sign and a label at a
/// beat of the window, or a stretch of time with `to` that colors its
/// cells. `y` is its line of the ruler. The kernel gives `kind` and `text`
/// to the marks that it makes, for `K`. A mark with `stays_to` shows at
/// the left edge with the sign `stays_sign` while its beat is left of the
/// edge and `stays_to` is right of it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(default)]
pub(crate) struct RulerMark {
    pub beat: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub whole: bool,
    pub priority: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_style: Option<String>,
    pub edge: bool,
    pub soft: bool,
    /// The styles that a text over this stretch takes, by its own style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restyle: Option<HashMap<String, String>>,
    /// The namespace and the id of the mark: the order of two marks of
    /// one priority.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ns: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stays_to: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stays_sign: Option<String>,
}

impl RulerMark {
    /// Put a mark that stays in sight at the left edge `left`, with its
    /// `stays_sign`, when its beat is left of the edge and its `stays_to`
    /// is right of it. True when it moved.
    fn stay_at(&mut self, left: f64) -> bool {
        let stays = self.stays_to.is_some_and(|stays_to| self.beat < left && stays_to > left);
        if stays {
            self.beat = left;
            self.sign.clone_from(&self.stays_sign);
        }
        stays
    }

    /// The order of the compositor: the higher priority first, then the
    /// namespace, then the id. `paw.ruler.describe` lists the marks of a
    /// column in this order.
    fn by_priority(&self, other: &Self) -> Ordering {
        other
            .priority
            .total_cmp(&self.priority)
            .then_with(|| self.ns.as_deref().unwrap_or("").cmp(other.ns.as_deref().unwrap_or("")))
            .then_with(|| self.id.unwrap_or(0.0).total_cmp(&other.id.unwrap_or(0.0)))
    }
}

/// What a view gives to compose its ruler: the time axis (`left`, `zoom`
/// and the closed time folds as `[from, to, width in cells]`), the columns
/// of the ruler, the end of the time of the scope, the marks of Lua with
/// the line of each (`lines`), the rows that the kernel makes, the time
/// of the window, and the errors of the rows and namespaces of Lua.
/// `range` is the time, in beats of the window, in which the marks of Lua
/// are all there: none when a row or a namespace reads the time in sight,
/// and the marks are those of the sight only.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct RulerAsk {
    pub width: i32,
    pub left: f64,
    pub zoom: f64,
    pub folds: Vec<[f64; 3]>,
    pub to: Option<f64>,
    pub range: Option<[f64; 2]>,
    pub marks: Vec<RulerMark>,
    pub lines: Vec<i32>,
    pub bars: Option<BarsRow>,
    pub beats: Option<BeatsRow>,
    pub errors: Vec<String>,
}

/// A mark as the compositor placed it: the line, the column of its time
/// (`x`), the cells that its sign and its label take (`x0` up to `x1`),
/// whether its sign is the one that the column shows (`top`), whether its
/// sign shows (`sign`, before its label when `inline`), and the label
/// shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Placed {
    pub mark: usize,
    pub y: i32,
    pub x: i32,
    pub x0: i32,
    pub x1: i32,
    pub top: bool,
    pub sign: bool,
    pub inline: bool,
    pub label: Option<String>,
}

/// A step of the paint of a ruler, in the cells of the ruler: a fill of
/// the style of a stretch that keeps the characters, or a text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RulerOp {
    Fill { x: i32, y: i32, w: i32, style: Option<String> },
    Text { x: i32, y: i32, text: String, style: Option<String> },
}

/// A ruler as the compositor made it: every mark (those of Lua first, in
/// their order, then those of the kernel), the marks in sight as placed,
/// its columns, the errors to show on its first line, and the indexes in
/// `marks` of the marks of Lua that stay in sight at the left edge (in
/// `marks` at the edge, with their `stays_sign`).
#[derive(Debug, Default)]
pub(crate) struct Composition {
    pub marks: Vec<RulerMark>,
    /// How many of `marks` came from Lua.
    pub from_lua: usize,
    pub placed: Vec<Placed>,
    pub width: i32,
    pub errors: Vec<String>,
    pub stayed: Vec<usize>,
}

/// The cells of one line as the labels take them, and the sign that each
/// column shows (an index into the placed marks).
#[derive(Default)]
struct Cells {
    taken: HashMap<i32, bool>,
    signs: HashMap<i32, usize>,
}

impl Cells {
    fn is_taken(&self, x: i32) -> bool {
        self.taken.get(&x).copied().unwrap_or(false)
    }

    fn take(&mut self, from: i32, to: i32) {
        for c in from..to {
            self.taken.insert(c, true);
        }
    }
}

/// The marks of one column of a line: the placed marks in the order of
/// priority, the one whose sign shows, and the highest priority.
struct Group {
    x: i32,
    list: Vec<usize>,
    top: Option<usize>,
    priority: f64,
}

/// One line of a ruler as the compositor places it.
struct Line<'a> {
    marks: &'a [RulerMark],
    placed: &'a mut [Placed],
    width: i32,
    blocked: &'a dyn Fn(i32) -> bool,
    cells: Cells,
    groups: Vec<Group>,
    at: HashMap<i32, usize>,
}

/// A label to place: its text, its priority, whether it is whole or
/// nothing, and the placed mark whose cells it takes.
struct Piece {
    text: String,
    priority: f64,
    whole: bool,
    placed: usize,
}

impl Line<'_> {
    fn mark(&self, placed: usize) -> &RulerMark {
        &self.marks[self.placed[placed].mark]
    }

    /// Whether a label of `priority` may cover the signs of column `x`:
    /// each is soft and of a lower priority.
    fn coverable(&self, x: i32, priority: f64) -> bool {
        let Some(&group) = self.at.get(&x) else { return true };
        self.groups[group].list.iter().all(|&p| {
            let m = self.mark(p);
            m.sign.is_none() || (m.soft && m.priority < priority)
        })
    }

    /// Hide the signs of column `x`, which a label covers.
    fn cover(&mut self, x: i32) {
        if let Some(&group) = self.at.get(&x) {
            for &p in &self.groups[group].list {
                self.placed[p].sign = false;
            }
        }
        self.cells.signs.remove(&x);
    }

    fn free(&self, x: i32, home: i32, priority: f64) -> bool {
        if x >= self.width || self.cells.is_taken(x) || (self.blocked)(x) {
            return false;
        }
        x == home || self.coverable(x, priority)
    }

    /// Put the marks of the line in their groups, and give each column the
    /// sign of its highest mark with a sign. A soft sign does not show in a
    /// column where a mark of a higher priority has a label, so that the
    /// label keeps its column.
    fn group(&mut self, mut list: Vec<usize>) {
        list.sort_by(|&a, &b| self.mark(a).by_priority(self.mark(b)));
        for p in list {
            let x = self.placed[p].x;
            let group = match self.at.get(&x) {
                Some(&group) => group,
                None => {
                    self.groups.push(Group { x, list: Vec::new(), top: None, priority: self.mark(p).priority });
                    self.at.insert(x, self.groups.len() - 1);
                    self.groups.len() - 1
                }
            };
            let labelled = self.groups[group].list.iter().any(|&q| self.mark(q).label.is_some() && self.mark(q).priority > self.mark(p).priority);
            self.groups[group].list.push(p);
            if self.mark(p).sign.is_some() {
                if self.groups[group].top.is_none() && !(self.mark(p).soft && labelled) {
                    self.groups[group].top = Some(p);
                    self.cells.signs.insert(x, p);
                    self.placed[p].top = true;
                } else {
                    self.placed[p].sign = false;
                }
            }
        }
    }

    /// The labels of the column of `group`: each text, the sign before the
    /// label of a mark whose sign the column does not show.
    fn pieces(&mut self, group: usize) -> Vec<Piece> {
        let (list, top) = (self.groups[group].list.clone(), self.groups[group].top);
        let mut pieces = Vec::new();
        for p in list {
            let m = self.mark(p);
            let (sign, whole, priority) = (m.sign.clone(), m.whole, m.priority);
            let Some(mut text) = m.label.clone() else { continue };
            if Some(p) != top
                && let Some(sign) = sign
            {
                text = sign + &text;
                self.placed[p].inline = true;
            }
            if !text.is_empty() {
                pieces.push(Piece { text, priority, whole, placed: p });
            }
        }
        pieces
    }

    /// Place the labels of a column from `start`, each in the room that
    /// the others left. Gives the cell after the last label.
    fn place_labels(&mut self, x: i32, start: i32, top: Option<usize>, pieces: Vec<Piece>) -> i32 {
        let mut at = start;
        for piece in pieces {
            let gap = i32::from(at > start);
            let mut stop = at;
            while self.free(stop, x, piece.priority) {
                stop += 1;
            }
            let flush = stop >= self.width || self.cells.signs.get(&stop).is_some_and(|&before| self.placed[before].sign);
            let room = stop - at - i32::from(!flush);
            let mut text = piece.text.clone();
            let mut w = text_width(&text) + gap;
            if w > room && !piece.whole && room - gap >= 2 {
                text = fit(&piece.text, room - gap, "…");
                w = text_width(&text) + gap;
            }
            if w <= room {
                let placed = &mut self.placed[piece.placed];
                placed.sign = placed.sign || placed.inline;
                placed.x0 = if Some(piece.placed) == top { x } else { at + gap };
                placed.x1 = at + w;
                let cut = text != piece.text;
                placed.label = Some(text);
                self.cells.take(at, at + w);
                at += w;
                if cut {
                    break;
                }
            }
        }
        at
    }

    /// Take the column's sign and the free cell after its labels: a soft
    /// sign of a lower priority there does not show. An edge in the free
    /// cell stays.
    fn close(&mut self, group: usize, start: i32, at: i32) {
        let (x, priority) = (self.groups[group].x, self.groups[group].priority);
        let after = if at > start { at } else { start - 1 };
        for c in start..=after {
            let sign = self.cells.signs.get(&c).copied();
            let under = c < at || sign.is_none_or(|sign| !self.mark(sign).edge);
            if c != x && sign.is_some() && !(under && self.coverable(c, priority)) {
                break;
            }
            self.cells.taken.insert(c, true);
            if c != x && sign.is_some() {
                self.cover(c);
            }
        }
    }

    /// Place the signs, then the labels of each column in the order of
    /// priority (the higher first).
    fn place(mut self, list: Vec<usize>) {
        self.group(list);
        let mut order: Vec<usize> = (0..self.groups.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.groups[a], &self.groups[b]);
            b.priority.total_cmp(&a.priority).then(a.x.cmp(&b.x))
        });
        for group in order {
            let (x, top) = (self.groups[group].x, self.groups[group].top);
            if let Some(top) = top
                && self.cells.is_taken(x)
            {
                self.placed[top].sign = false;
                self.cells.signs.remove(&x);
                continue;
            }
            if top.is_none() && (self.cells.is_taken(x) || (self.blocked)(x)) {
                continue;
            }
            let start = if top.is_some() { x + 1 } else { x };
            let pieces = self.pieces(group);
            let at = self.place_labels(x, start, top, pieces);
            if top.is_some() {
                self.cells.taken.insert(x, true);
            }
            self.close(group, start, at);
        }
    }
}

impl RulerAsk {
    /// The closed time folds of the ask at `zoom` columns a beat, each
    /// with its width in the beats of the view.
    pub(crate) fn folds_at(&self, zoom: f64) -> Vec<paw_scene::props::Jump> {
        self.folds.iter().map(|&[from, to, cells]| paw_scene::props::Jump(from, to, cells / zoom)).collect()
    }

    /// Whether the marks of Lua are all there for the time in sight of
    /// `axis`: the ask has a range, and the sight is inside it.
    pub(crate) fn covers(&self, axis: &TimeAxis<'_>) -> bool {
        self.range.is_some_and(|[from, to]| axis.left() >= from && axis.beat_of(f64::from(self.width)) <= to)
    }
}

impl Composition {
    /// Compose the ruler of `ask` on `axis`: the marks of Lua and the
    /// marks that the kernel makes for the rows `bars` and `beats` in the
    /// time of `clock`. A mark of Lua that stays in sight is at the left
    /// edge of `axis` with its `stays_sign`.
    pub(crate) fn compose(ask: &RulerAsk, axis: &TimeAxis<'_>, clock: &Clock<'_>) -> Composition {
        let RulerAsk { width, to, bars, beats, .. } = ask;
        let (width, to) = (*width, *to);
        let mut marks = ask.marks.clone();
        let mut lines = ask.lines.clone();
        let mut stays = vec![false; marks.len()];
        for (mark, stays) in marks.iter_mut().zip(&mut stays) {
            *stays = mark.stay_at(axis.left());
        }
        let from_lua = marks.len();
        lines.resize(from_lua, 0);
        if let Some(bars) = bars {
            for (mark, y) in bars.marks(axis, width, clock) {
                marks.push(mark);
                lines.push(y);
            }
        }
        if let Some(beats) = beats {
            for mark in beats.marks(axis, width, clock) {
                marks.push(mark);
                lines.push(beats.y);
            }
        }
        let mut placed = Vec::new();
        let mut by_line: HashMap<i32, Vec<usize>> = HashMap::new();
        for (index, (mark, &y)) in marks.iter().zip(&lines).enumerate() {
            let Some(p) = Self::put(mark, index, y, axis, width, to) else { continue };
            if mark.to.is_none() {
                by_line.entry(y).or_default().push(placed.len());
            }
            placed.push(p);
        }
        let scope_end = to.map_or(width, |to| axis.x_of(to));
        let blocked = |x: i32| x >= scope_end || axis.fold_at(x);
        for list in by_line.into_values() {
            let line = Line { marks: &marks, placed: &mut placed, width, blocked: &blocked, cells: Cells::default(), groups: Vec::new(), at: HashMap::new() };
            line.place(list);
        }
        let stayed = stays.iter().enumerate().filter_map(|(index, &stays)| stays.then_some(index)).collect();
        Composition { marks, from_lua, placed, width, errors: ask.errors.clone(), stayed }
    }

    /// A mark in the columns of `axis`, or none when it is not in sight:
    /// out of the columns, after the end of the scope (`to`), or inside a
    /// time fold. An edge stays in the cell before its column.
    fn put(mark: &RulerMark, index: usize, y: i32, axis: &TimeAxis<'_>, width: i32, to: Option<f64>) -> Option<Placed> {
        let placed = Placed { mark: index, y, sign: mark.sign.is_some(), ..Placed::default() };
        if let Some(end) = mark.to {
            let (x0, x1) = (axis.x_of(mark.beat), axis.x_of(end));
            let placed = Placed { x: x0, x0: x0.max(0), x1: x1.min(width), ..placed };
            return (placed.x1 > placed.x0).then_some(placed);
        }
        if to.is_some_and(|to| mark.beat > to + NEAR || (mark.beat > to - NEAR && !mark.edge)) {
            return None;
        }
        let x = axis.x_of(mark.beat) - i32::from(mark.edge);
        let shown = x >= 0 && x < width && (mark.edge || !axis.folded(mark.beat));
        shown.then_some(Placed { x, x0: x, x1: x + 1, ..placed })
    }

    /// The columns of line `y` that a label takes, as runs `[from, to)`:
    /// the cells after a sign that its label takes, and each cell of a
    /// label that shows in place of its sign. The cap of the playhead keeps
    /// off them.
    pub(crate) fn label_spans(&self, y: i32) -> Vec<[i32; 2]> {
        let mut shown: Vec<Option<&Placed>> = vec![None; cast::count(self.width)];
        for placed in self.placed.iter().filter(|placed| placed.y == y && self.marks[placed.mark].to.is_none() && (placed.sign || placed.label.is_some())) {
            for x in placed.x0.max(0)..placed.x1.min(self.width) {
                let cell = &mut shown[cast::count(x)];
                cell.get_or_insert(placed);
            }
        }
        let mut spans: Vec<[i32; 2]> = Vec::new();
        for (x, placed) in (0..).zip(shown) {
            let takes = placed.is_some_and(|placed| placed.label.is_some() && x >= if placed.top { placed.x + 1 } else { placed.x0 });
            match spans.last_mut() {
                Some(span) if takes && span[1] == x => span[1] = x + 1,
                _ if takes => spans.push([x, x + 1]),
                _ => {}
            }
        }
        spans
    }

    /// The paint of the ruler: the stretches, the lower priority first;
    /// then the signs and the labels, each character in the style that the
    /// stretch on top there gives it; then the errors on the first line.
    pub(crate) fn paint(&self) -> Vec<RulerOp> {
        let mut ranges: Vec<&Placed> = self.placed.iter().filter(|p| self.marks[p.mark].to.is_some()).collect();
        ranges.sort_by(|a, b| self.marks[b.mark].by_priority(&self.marks[a.mark]));
        let mut ops: Vec<RulerOp> = ranges.iter().map(|p| RulerOp::Fill { x: p.x0, y: p.y, w: p.x1 - p.x0, style: self.marks[p.mark].style.clone() }).collect();
        for p in &self.placed {
            let m = &self.marks[p.mark];
            if m.to.is_some() {
                continue;
            }
            if p.top
                && p.sign
                && let Some(sign) = &m.sign
            {
                self.write(&mut ops, &ranges, (p.x, p.y), sign, m.style.as_deref());
            }
            if let Some(label) = &p.label {
                let x = if p.top { p.x + 1 } else { p.x0 };
                self.write(&mut ops, &ranges, (x, p.y), label, m.label_style.as_deref().or(m.style.as_deref()));
            }
        }
        if !self.errors.is_empty() {
            let mut errors = self.errors.clone();
            errors.sort();
            ops.push(RulerOp::Text { x: 0, y: 0, text: fit(&errors.join(" · "), self.width, "…"), style: Some("Error".to_owned()) });
        }
        ops
    }

    /// Write `text` at `(x, y)`, one run for each stretch of characters
    /// of one style.
    fn write(&self, ops: &mut Vec<RulerOp>, ranges: &[&Placed], (mut x, y): (i32, i32), text: &str, style: Option<&str>) {
        let mut run: Option<(i32, String, Option<String>)> = None;
        for ch in text.chars() {
            let style = self.style_at(ranges, x, y, style);
            match &mut run {
                Some((_, text, same)) if *same == style => text.push(ch),
                _ => {
                    if let Some((x, text, style)) = run.take() {
                        ops.push(RulerOp::Text { x, y, text, style });
                    }
                    run = Some((x, ch.to_string(), style));
                }
            }
            x += text_width(ch.encode_utf8(&mut [0; 4]));
        }
        if let Some((x, text, style)) = run {
            ops.push(RulerOp::Text { x, y, text, style });
        }
    }

    /// The style of a text at a cell: what the stretch on top there with
    /// styles of its own gives it.
    fn style_at(&self, ranges: &[&Placed], x: i32, y: i32, style: Option<&str>) -> Option<String> {
        for range in ranges.iter().rev() {
            let restyle = self.marks[range.mark].restyle.as_ref();
            if range.y == y && x >= range.x0 && x < range.x1 && let Some(restyle) = restyle {
                return style.and_then(|style| restyle.get(style).cloned()).or_else(|| style.map(str::to_owned));
            }
        }
        style.map(str::to_owned)
    }
}
