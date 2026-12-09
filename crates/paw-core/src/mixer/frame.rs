//! The body of a window of the mixer (`views/mixer.tl`): the columns from
//! the scroll, the `›` when more columns follow, the rule and the strip of
//! the master, the brackets over the groups and the scale of dB.

use paw_scene::cells::{Rect, fit, text_width};

use super::live::StripPiece;
use super::rows::Here;
use super::strip::{self, Column, Facts};
use super::{Area, Hit, HitAction, Look, Pen, StripLive, Surface, fader_row};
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
    /// The row of the cursor, when the window has the keys.
    pub here: Option<&'a Here>,
    /// The places (from 1) of the columns of the set of visual mode.
    pub chosen: &'a [usize],
    /// The first column that showed last, from 0.
    pub scroll: usize,
    pub facts: &'a dyn Fn(Id) -> Facts,
}

/// What the painter drew: the places of each strip (the master last), the
/// first column, how many show, the columns of a strip, the hits and the
/// live parts.
pub(crate) struct Painted {
    pub strips: Vec<Placed>,
    pub scroll: usize,
    pub shown: usize,
    pub sw: i32,
    pub hits: Vec<Hit>,
    pub live: Vec<StripLive>,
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

/// Draw the body `body` of a window of the mixer.
pub(crate) fn paint<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, body: Area, frame: &Frame<'_>) -> Painted {
    let (w, h) = (body.w, body.h);
    pen.plain(body, Rect { x: 0, y: 0, w, h });
    pen.fill(body, Rect { x: 0, y: 0, w, h }, Some(' '), "PartHeader");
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
    let mut placed_all = Vec::new();
    let mut live = Vec::new();
    let mut xs = Vec::new();
    let mut x = SCALE;
    let place = Place { look, body, here: frame.here, sw, top };
    for (i, entry) in list.iter().enumerate().skip(scroll).take(shown) {
        let selected = frame.cursor_part == Some(entry.id) || frame.chosen.contains(&(i + 1));
        let facts = (frame.facts)(entry.id);
        let mark = entry.folded.then_some(look.closed.as_str());
        placed_all.push(place.column(pen, x, &facts, selected, mark, &mut live));
        xs.push((i, x));
        x += sw;
    }
    if scroll + shown < count {
        pen.text(body, x - 1, top, &look.more, Some("PartIndex"));
        x += MORE;
    }
    pen.fill(body, Rect { x, y: 0, w: 1, h }, Some(look.strip_sep), "Rule");
    let master = (frame.facts)(frame.master);
    let master_placed = place.column(pen, x + 1, &master, frame.cursor_part == Some(frame.master), None, &mut live);
    if top > 0 {
        brackets(pen, look, body, list, &xs, sw);
    }
    scale(pen, body, &master_placed);
    placed_all.push(master_placed);
    let hits = std::mem::take(&mut pen.hits);
    Painted { strips: placed_all, scroll, shown, sw, hits, live }
}

/// What each column of a frame shares: the look, the body, the row of the
/// cursor, the columns of a strip and the first line of the strips.
struct Place<'a> {
    look: &'a Look,
    body: Area,
    here: Option<&'a Here>,
    sw: i32,
    top: i32,
}

impl Place<'_> {
    /// Draw the strip of `facts` at `x`, with its live parts and the row of
    /// the cursor when it is `selected`. Gives its places in the body.
    fn column<S: Surface>(&self, pen: &mut Pen<'_, S>, x: i32, facts: &Facts, selected: bool, mark: Option<&str>, live: &mut Vec<StripLive>) -> Placed {
        let (look, body) = (self.look, self.body);
        let here = if selected { self.here } else { None };
        let column = Column { facts, selected, here, width: self.sw, mark, top: self.top };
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
        if let Some(here) = here {
            strip::mark_row(pen, look, body, &placed, here);
        }
        placed
    }
}

/// The bracket over the columns of each group that shows: `╭─Drums──╮`
/// from the column of the group to the column of its last member.
fn brackets<S: Surface>(pen: &mut Pen<'_, S>, look: &Look, body: Area, list: &[Entry], xs: &[(usize, i32)], sw: i32) {
    for (n, &(i, x)) in xs.iter().enumerate() {
        let entry = &list[i];
        if !entry.group {
            continue;
        }
        let mut last = n;
        while xs.get(last + 1).is_some_and(|&(j, _)| list[j].around.contains(&entry.id)) {
            last += 1;
        }
        let (from, to) = (x + 1, xs[last].1 + sw - 1);
        let inner = to - from - 1;
        let text = format!("{}{}", look.h, entry.name);
        let have = text_width(&text);
        let text = if have > inner { fit(&text, inner, &look.ellipsis) } else { format!("{text}{}", look.h.repeat(usize::try_from(inner - have).unwrap_or(0))) };
        pen.text(body, from, 0, &format!("{}{text}{}", look.tl, look.tr), Some("PartIndex"));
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
            pen.text(body, SCALE - 1 - text_width(&label), row, &label, Some(if mark == 0 { "FaderZero" } else { "MeterScale" }));
        }
        last = Some(row);
    }
}
