//! `paw.api`: the pickers (`crate::pick`). `paw.pick` opens a picker with
//! its lines and keeps its items, its preview and its actions. The kernel
//! keeps what is typed, the matches, the selection and the marks of the
//! picker of each seat, and draws its list.

use schemars::JsonSchema;
use serde::Serialize;

use crate::grid::Rect;
use crate::pick::draw::{DrawArea, Op};
use crate::pick::matcher::{self, Mode};
use crate::pick::{Changed, LuaMatch, PickLine, PickOpen, PickSet, PickState, Picker};

use super::Shared;
use super::typed::{Data, Many};

/// A line that matches a query (`pick_filter`): its number in the list,
/// from 1, and its score.
#[derive(Clone, Copy, Debug, Serialize, JsonSchema)]
pub(crate) struct PickFound {
    pub line: usize,
    pub score: f64,
}

fn no_picker() -> mlua::Error {
    mlua::Error::runtime("no picker is open in this seat")
}

/// Run `change` on the picker of the seat whose turn it is.
fn with_picker<R>(sh: &Shared, change: impl FnOnce(&mut Picker) -> R) -> mlua::Result<R> {
    let seat = sh.view_state.borrow().seat();
    sh.pickers.borrow_mut().get_mut(seat).map(change).ok_or_else(no_picker)
}

/// Write the operations of a picker on the screen of the seat, at the
/// place of `area`.
fn paint(sh: &Shared, area: &DrawArea, ops: Vec<Op>) {
    let clip = Rect { x: area.cx, y: area.cy, w: area.cw, h: area.ch };
    let highlights = sh.screen.highlights.borrow();
    let mut grid = sh.screen.grid.borrow_mut();
    let mut scenes = sh.scenes.borrow_mut();
    for op in ops {
        match op {
            Op::Text { x, y, text, style } => {
                let style = style.map(|name| highlights.get(name)).unwrap_or_default();
                scenes.text(clip, area.x + x, area.y + y, &text, style);
                grid.text(clip, area.x + x, area.y + y, &text, style);
            }
            Op::Fill { x, y, w, h, ch, style } => {
                let style = highlights.get(style);
                let cells = Rect { x: area.x + x, y: area.y + y, w, h };
                scenes.fill(clip, cells, ch, style);
                grid.fill(clip, cells, ch, style);
            }
            Op::Cursor { x, y } => {
                let at = (u16::try_from(area.x + x).unwrap_or(0), u16::try_from(area.y + y).unwrap_or(0));
                sh.screen.cursor.set(Some(at));
            }
        }
    }
}

functions! {
    /// How well `query` matches `text` in `mode` (fuzzy by default; not
    /// regex, which is Lua's): the score, higher is better, and the bytes
    /// matched, from 1, in order. Nil when a word of the query does not
    /// match.
    fn pick_match(_, _sh, query: String, text: String, mode: Option<Data<Mode>>) -> Many<(Option<f64>, Option<Vec<usize>>)> {
        let found = matcher::match_text(&query, &text, mode.map_or(Mode::Fuzzy, |mode| mode.0));
        Ok(Many(match found {
            Some((score, positions)) => (Some(score), Some(positions.into_iter().map(|p| p + 1).collect())),
            None => (None, None),
        }))
    }
    /// The lines of `lines` that match `query` in `mode` (not regex), best
    /// first. An empty query keeps each line, in its order.
    fn pick_filter(_, _sh, query: String, lines: Data<Vec<PickLine>>, mode: Option<Data<Mode>>) -> Vec<PickFound> {
        let lines: Vec<matcher::Line> = lines.0.into_iter().map(Into::into).collect();
        let found = matcher::filter(&query, &lines, 0..lines.len(), mode.map_or(Mode::Fuzzy, |mode| mode.0));
        Ok(found.into_iter().map(|m| PickFound { line: m.index + 1, score: m.score }).collect())
    }
    /// Open the picker of the seat, in place of the one it had.
    fn pick_open(_, sh, open: Data<PickOpen>) -> () {
        sh.pickers.borrow_mut().open(sh.view_state.borrow().seat(), open.0);
        Ok(())
    }
    /// Close the picker of the seat.
    fn pick_close(_, sh) -> () {
        sh.pickers.borrow_mut().close(sh.view_state.borrow().seat());
        Ok(())
    }
    /// The picker of the seat: what is typed, the selection, the counts and
    /// the lines marked. Nil when it has none.
    fn pick_state(_, sh) -> Option<PickState> {
        Ok(sh.pickers.borrow().get(sh.view_state.borrow().seat()).map(Picker::state))
    }
    /// The lines of the picker of the seat that match, from 1, best first.
    fn pick_matches(_, sh) -> Vec<usize> {
        with_picker(&sh, |picker| picker.matches())
    }
    /// Give the key `key` to the picker of the seat: a move, a mark, or an
    /// edit of what is typed. Gives what it changed, or nil when the
    /// picker does not take the key.
    fn pick_key(_, sh, key: String) -> Option<Changed> {
        with_picker(&sh, |picker| picker.key(&key))
    }
    /// Change what is typed, the mode, the selection or the marks of the
    /// picker of the seat.
    fn pick_set(_, sh, set: Data<PickSet>) -> () {
        with_picker(&sh, |picker| picker.set(set.0))
    }
    /// The matches that Lua found for what is typed, when Lua filters (a
    /// regular expression, or a picker that ranks its lines): in their
    /// order, or by their score when `sort`.
    fn pick_matches_set(_, sh, found: Data<Vec<LuaMatch>>, sort: bool) -> () {
        with_picker(&sh, |picker| picker.set_matches(&found.0, sort))
    }
    /// Add lines at the end of the picker of the seat. They match after
    /// `pick_refilter`.
    fn pick_add(_, sh, lines: Data<Vec<PickLine>>) -> () {
        with_picker(&sh, |picker| picker.add(lines.0))
    }
    /// Filter each line of the picker of the seat again.
    fn pick_refilter(_, sh) -> () {
        with_picker(&sh, Picker::refilter_all)
    }
    /// Give the line `line` (from 1) of the picker of the seat other texts.
    fn pick_line_set(_, sh, line: usize, given: Data<PickLine>) -> () {
        with_picker(&sh, |picker| picker.set_line(line, given.0))
    }
    /// The note before the count of the picker of the seat, or none.
    fn pick_note(_, sh, note: Option<String>) -> () {
        with_picker(&sh, |picker| picker.set_note(note))
    }
    /// Draw the picker of the seat in `area`: the query line, the list and
    /// the line of keys. It puts the cursor after what is typed.
    fn pick_draw(_, sh, area: Data<DrawArea>) -> () {
        let ops = with_picker(&sh, |picker| picker.draw(&area.0))?;
        paint(&sh, &area.0, ops);
        Ok(())
    }
    /// The modal view that takes the next key of the seat, or nil when a
    /// prompt, a macro that records or a key that waits takes it first.
    /// The kernel reads the keys of a picker while this is its view.
    fn keys_reader_set(_, sh, view: Option<String>) -> () {
        sh.pickers.borrow_mut().set_reader(sh.view_state.borrow().seat(), view);
        Ok(())
    }
}
