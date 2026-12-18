//! The body of a window of the mixer (`views/mixer.tl`): the columns from
//! the scroll, the `›` when more columns follow, the rule and the strip of
//! the master, the brackets over the groups and the scale of dB.

use paw_scene::cells::{Rect, fit, text_width};

use super::live::StripPiece;
use super::rows::{Here, RowMark};
use super::strip::{self, Column, Facts};
use super::{Area, Hit, HitAction, Look, Pen, StripLive, Surface, fader_row};
use crate::cast;
use crate::model::Id;

pub(crate) use super::strip::Placed;

/// Columns of the scale of dB at the left.
const SCALE: i32 = 4;
/// Columns of the `›` after the last column.
const MORE: i32 = 2;
/// The levels that the scale names.
const MARKS: [i32; 6] = [6, 0, -6, -12, -24, -48];

/// A part that has a column, as the frame reads it.
pub(crate) struct Entry {
    pub id: Id,
    /// The name of the part, which the bracket of a group shows.
    pub name: String,
    /// The groups that the part is in, the nearest first.
    pub around: Vec<Id>,
    /// The part is a group with members: a bracket goes over them.
    pub group: bool,
    /// The part is a group folded into its row.
    pub folded: bool,
}

/// What a window of the mixer shows: its columns, the master, the cursor
/// and the scroll.
pub(crate) struct Frame<'a> {
    pub columns: &'a [Entry],
    pub master: Id,
    pub cursor_part: Option<Id>,
    /// The row of the cursor.
    pub here: Option<&'a Here>,
    /// The groups that mark the row of the cursor.
    pub row_mark: &'a RowMark,
    /// The places (from 1) of the columns of the set of visual mode.
    pub chosen: &'a [usize],
    /// The first column that showed last, from 0.
    pub scroll: usize,
    pub facts: &'a dyn Fn(Id) -> Facts,
}

/// What the painter drew: the places of each strip (the master last), the
/// first column, how many show, the columns of a strip, the hits, the
/// live parts, and what a later frame needs to keep the cells of a strip.
pub(crate) struct Painted {
    pub strips: Vec<Placed>,
    pub scroll: usize,
    pub shown: usize,
    pub sw: i32,
    pub hits: Vec<Hit>,
    pub live: Vec<StripLive>,
    pub kept: Kept,
}

/// Where a frame puts its columns: the first that shows, how many show,
/// the columns of a strip, the first line of the strips, the part and the
/// place of each column, the place of the master, and the `›` when more
/// columns follow. Two frames with the same layout draw the same cells
/// outside the strips.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layout {
    scroll: usize,
    shown: usize,
    sw: i32,
    top: i32,
    columns: Vec<(Id, i32)>,
    master_x: i32,
    more: bool,
}

/// Each input of the cells of one strip: its facts, the cursor on it, the
/// row of the cursor with the groups that mark it, and the mark before
/// its name. The place and the width of the strip are in the [`Layout`].
/// Two strips with the same stamp in the same layout draw the same cells.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StripStamp {
    facts: Facts,
    selected: bool,
    here: Option<Marked>,
    mark: Option<String>,
}

/// The row of the cursor on a strip, and the groups that mark it.
#[derive(Clone, Debug, PartialEq)]
struct Marked {
    row: Here,
    groups: RowMark,
}

/// What a frame drew, for a later frame on the same cells: the layout,
/// and the stamp of each strip that shows, the master last.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kept {
    layout: Layout,
    stamps: Vec<StripStamp>,
}

/// The columns that a strip takes in a body `w` wide, the gap included.
fn strip_width(w: i32) -> i32 {
    if w + 1 < 80 { 8 } else { 10 }
}

/// Whether the columns from `first` to `last` (from 1) fit in `w` cells
/// with the master.
pub(super) fn fits(count: usize, first: usize, last: usize, w: i32, sw: i32) -> bool {
    let n = i32::try_from(last + 1 - first).unwrap_or(i32::MAX / 64);
    let more = if last < count { MORE } else { 0 };
    SCALE + n * sw + 1 + sw + more <= w
}

/// How many columns from `first` show in `w` cells: one at least.
pub(super) fn room(count: usize, first: usize, w: i32, sw: i32) -> usize {
    let mut n = 1;
    while first + n <= count && fits(count, first, first + n, w, sw) {
        n += 1;
    }
    n
}

/// The first column that shows so that the column of the cursor at
/// `index` (from 1) shows, from the scroll `scroll` of the last frame.
pub(super) fn scrolled(count: usize, index: usize, scroll: usize, w: i32, sw: i32) -> usize {
    let mut scroll = scroll.min(index.saturating_sub(1));
    while index > scroll + room(count, scroll + 1, w, sw) {
        scroll += 1;
    }
    while scroll > 0 && scroll + 1 + room(count, scroll, w, sw) > count + 1 {
        scroll -= 1;
    }
    scroll
}

/// Where `frame` puts its columns in a body `w` wide.
fn layout(frame: &Frame<'_>, w: i32) -> Layout {
    let sw = strip_width(w);
    let list = frame.columns;
    let count = list.len();
    let mut index = frame.cursor_part.and_then(|part| list.iter().position(|entry| entry.id == part)).map_or(1, |i| i + 1);
    if frame.cursor_part == Some(frame.master) {
        index = count;
    }
    let scroll = scrolled(count, index, frame.scroll, w, sw);
    let shown = room(count, scroll + 1, w, sw).min(count - scroll);
    let top = i32::from(list.iter().any(|entry| entry.group));
    let columns: Vec<(Id, i32)> = (0..).zip(list.iter().skip(scroll).take(shown)).map(|(n, entry)| (entry.id, SCALE + n * sw)).collect();
    let more = scroll + shown < count;
    let after = SCALE + i32::try_from(shown).unwrap_or(0) * sw + if more { MORE } else { 0 };
    Layout { scroll, shown, sw, top, columns, master_x: after + 1, more }
}

impl Frame<'_> {
    /// The row of the cursor and its groups, for a strip that the cursor
    /// is on (`selected`). None for another strip.
    fn marked(&self, selected: bool) -> Option<Marked> {
        let row = self.here.filter(|_| selected)?;
        Some(Marked { row: row.clone(), groups: self.row_mark.clone() })
    }

    /// The stamp of the column `i` (from 0) of the frame, with `facts`.
    fn stamp(&self, look: &Look, i: usize, facts: Facts) -> StripStamp {
        let entry = &self.columns[i];
        let selected = self.cursor_part == Some(entry.id) || self.chosen.contains(&(i + 1));
        let mark = entry.folded.then(|| look.closed.clone());
        StripStamp { here: self.marked(selected), facts, selected, mark }
    }

    /// The stamp of the strip of the master, with `facts`.
    fn master_stamp(&self, facts: Facts) -> StripStamp {
        let selected = self.cursor_part == Some(self.master);
        StripStamp { here: self.marked(selected), facts, selected, mark: None }
    }
}

/// Draw the body `body` of a window of the mixer.
pub(crate) fn paint<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, body: Area, frame: &Frame<'_>) -> Painted {
    let (w, h) = (body.w, body.h);
    pen.canvas.plain(body, Rect { x: 0, y: 0, w, h });
    pen.canvas.paint(body, Rect { x: 0, y: 0, w, h }, Some(' '), "PartHeader");
    let layout = layout(frame, w);
    let mut placed_all = Vec::new();
    let mut live = Vec::new();
    let mut stamps = Vec::new();
    let place = Place { look, body, sw: layout.sw, top: layout.top };
    for (n, &(id, x)) in layout.columns.iter().enumerate() {
        let stamp = frame.stamp(look, layout.scroll + n, (frame.facts)(id));
        placed_all.push(place.column(pen, x, &stamp, &mut live));
        stamps.push(stamp);
    }
    let x = layout.master_x - 1;
    if layout.more {
        pen.canvas.text(body, x - MORE - 1, layout.top, &look.more, Some("PartIndex"));
    }
    pen.canvas.paint(body, Rect { x, y: 0, w: 1, h }, Some(look.strip_sep), "Rule");
    let master = frame.master_stamp((frame.facts)(frame.master));
    let master_placed = place.column(pen, layout.master_x, &master, &mut live);
    stamps.push(master);
    if layout.top > 0 {
        brackets(pen, look, body, frame.columns, &layout);
    }
    scale(pen, body, &master_placed);
    placed_all.push(master_placed);
    let hits = std::mem::take(&mut pen.hits);
    let (scroll, shown, sw) = (layout.scroll, layout.shown, layout.sw);
    Painted { strips: placed_all, scroll, shown, sw, hits, live, kept: Kept { layout, stamps } }
}

/// Draw again only the strips of `frame` whose stamp is not the stamp in
/// `kept`, over the cells of the frame that `kept` tells of: the other
/// cells stay. Gives what the cells show now, or none, with nothing
/// drawn, when the columns of `frame` go elsewhere.
pub(crate) fn repaint<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, body: Area, frame: &Frame<'_>, kept: &Kept) -> Option<Kept> {
    let layout = layout(frame, body.w);
    if layout != kept.layout {
        return None;
    }
    let place = Place { look, body, sw: layout.sw, top: layout.top };
    let strips = layout.columns.iter().enumerate().map(|(n, &(id, x))| (x, frame.stamp(look, layout.scroll + n, (frame.facts)(id))));
    let master = (layout.master_x, frame.master_stamp((frame.facts)(frame.master)));
    let mut stamps = Vec::with_capacity(kept.stamps.len());
    for ((x, stamp), before) in strips.chain([master]).zip(&kept.stamps) {
        if stamp != *before {
            pen.canvas.plain(body, Rect { x, y: layout.top, w: layout.sw - 1, h: body.h - layout.top });
            place.column(pen, x, &stamp, &mut Vec::new());
        }
        stamps.push(stamp);
    }
    pen.hits.clear();
    Some(Kept { layout, stamps })
}

/// What each column of a frame shares: the look, the body, the columns of
/// a strip and the first line of the strips.
struct Place<'a> {
    look: &'a Look,
    body: Area,
    sw: i32,
    top: i32,
}

impl Place<'_> {
    /// Draw the strip of `stamp` at `x`, with its live parts and the row
    /// of the cursor. Gives its places in the body.
    fn column<S: Surface>(&self, pen: &mut Pen<'_, S>, x: i32, stamp: &StripStamp, live: &mut Vec<StripLive>) -> Placed {
        let (look, body, facts) = (self.look, self.body, &stamp.facts);
        let here = stamp.here.as_ref().map(|marked| &marked.row);
        let column = Column { facts, selected: stamp.selected, here, width: self.sw, mark: stamp.mark.as_deref(), top: self.top };
        let placed = strip::moved(strip::draw(pen, look, body, x, &column), self.top);
        if placed.rows > 0 {
            let peak_action = || HitAction { kind: "peak", part: facts.id, index: None, flag: None };
            pen.hit(body, Rect { x: placed.x + 1, y: placed.fader, w: 2, h: 1 }, peak_action());
            let peak_w = 5.min(placed.w - 1);
            let peak = Rect { x: placed.x + placed.w - peak_w, y: placed.fader + placed.rows, w: peak_w, h: 1 };
            pen.hit(body, peak, peak_action());
            let on_screen = |rect: Rect| Rect { x: body.x + rect.x, y: body.y + rect.y, ..rect };
            let meter = on_screen(Rect { x: placed.x + 1, y: placed.fader, w: 2, h: placed.rows });
            let peak = on_screen(peak);
            live.push(StripLive::meter(meter, meter.intersect(&body.clip), facts.id, look));
            live.push(StripLive { rect: peak, clip: peak.intersect(&body.clip), part: facts.id, piece: StripPiece::Peak });
        }
        if let Some(Marked { row, groups }) = &stamp.here {
            strip::mark_row(pen, look, body, &placed, row, groups);
        }
        placed
    }
}

/// The bracket over the columns of each group that shows: `╭─Drums──╮`
/// from the column of the group to the column of its last member.
fn brackets<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, body: Area, list: &[Entry], layout: &Layout) {
    let shown = &list[layout.scroll..layout.scroll + layout.shown];
    for (n, (entry, &(_, x))) in shown.iter().zip(&layout.columns).enumerate() {
        if !entry.group {
            continue;
        }
        let mut last = n;
        while shown.get(last + 1).is_some_and(|next| next.around.contains(&entry.id)) {
            last += 1;
        }
        let (from, to) = (x + 1, layout.columns[last].1 + layout.sw - 1);
        let inner = to - from - 1;
        let text = format!("{}{}", look.h, entry.name);
        let have = text_width(&text);
        let text = if have > inner { fit(&text, inner, &look.ellipsis) } else { format!("{text}{}", look.h.repeat(cast::count(inner - have))) };
        pen.canvas.text(body, from, 0, &format!("{}{text}{}", look.tl, look.tr), Some("PartIndex"));
    }
}

/// The scale beside the strip of the master, on the rows of the travel of
/// its fader.
fn scale<S: Surface>(pen: &mut Pen<'_, S>, body: Area, block: &Placed) {
    if block.rows < 6 {
        return;
    }
    let mut last = None;
    for mark in MARKS {
        let row = block.y + block.rows - 1 - fader_row(f64::from(mark), block.rows);
        let label = if mark > 0 { format!("+{mark}") } else { mark.to_string() };
        if last != Some(row) {
            pen.canvas.text(body, SCALE - 1 - text_width(&label), row, &label, Some(if mark == 0 { "FaderZero" } else { "MeterScale" }));
        }
        last = Some(row);
    }
}
