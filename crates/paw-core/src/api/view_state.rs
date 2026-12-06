//! `paw.api`: the state of the views of each seat that the kernel keeps
//! (`crate::view_state`): the edit cursor, the scroll of each window, and
//! the events of their changes that Lua listens for.

use crate::model::Id;
use crate::view_state::{Cursor, Scroll, SeatId, WindowId};

use super::Shared;
use super::typed::Many;

/// The part of the cursor that the engine plays MIDI input on, when the
/// cursor of the instance moved to another part: none on the master.
fn follow_cursor(sh: &Shared, before: Option<Id>, now: Option<Id>) {
    let mut session = sh.session.borrow_mut();
    let master = session.doc.project.master.id();
    if before != now {
        session.set_follow(now.filter(|&part| part != master));
    }
}

functions! {
    /// Forget the state of the views of the seat `seat`, which closed.
    fn view_seat_close(_, sh, seat: SeatId) -> () {
        sh.view_state.borrow_mut().close(seat);
        Ok(())
    }
    /// The edit cursor of the seat: its part, its tick, the tick that the
    /// last move of time asked for, and the automation lane, the take lane
    /// and the clip lane rows it is on.
    fn cursor_get(_, sh) -> Many<(Option<Id>, i64, i64, Option<Id>, Option<u32>, Option<Id>)> {
        let cursor = sh.view_state.borrow().cursor();
        Ok(Many((cursor.part, cursor.tick, cursor.want, cursor.lane, cursor.take, cursor.source)))
    }
    /// Put the edit cursor of the seat on `part` (with one of its rows),
    /// at `tick`, with `want` the tick that the move asked for. It is no
    /// undo step. The event `cursor.moved` tells a listener at the end of
    /// the turn. While the engine follows the cursor (`cursor_follow`), a
    /// move of the cursor of the instance to another part plays MIDI input
    /// on that part. Gives whether the cursor moved.
    fn cursor_set(_, sh, part: Option<Id>, lane: Option<Id>, take: Option<u32>, source: Option<Id>, tick: i64, want: i64) -> bool {
        let (seat, before, moved) = {
            let mut states = sh.view_state.borrow_mut();
            let before = states.cursor().part;
            let moved = states.set_cursor(Cursor { part, lane, take, source, tick, want });
            (states.seat(), before, moved)
        };
        if moved && seat == 0 && sh.view_state.borrow().follows() {
            follow_cursor(&sh, before, part);
        }
        Ok(moved)
    }
    /// While `on`, the engine plays MIDI input on the part of the cursor
    /// of the instance, when no part is armed
    /// (`paw.opt.midi_follows_selection`).
    fn cursor_follow(_, sh, on: bool) -> () {
        sh.view_state.borrow_mut().set_follows(on);
        Ok(())
    }
    /// Where the cursor of the instance was before the last project
    /// opened, or nil.
    fn cursor_closed(_, sh) -> Option<Cursor> {
        Ok(sh.view_state.borrow().closed())
    }
    /// A number that goes up at each move of a cursor of any seat.
    fn cursor_revision(_, sh) -> u64 {
        Ok(sh.view_state.borrow().revision())
    }
    /// The scroll of the window `window` of the view `view` in the seat:
    /// its `left` and its `top`. Nil before the first scroll. Window 0 is
    /// the view while no window shows it.
    fn view_scroll(_, sh, window: WindowId, view: String) -> Many<(Option<f64>, Option<i64>)> {
        let scroll = sh.view_state.borrow().scroll(window, &view);
        Ok(Many((scroll.map(|scroll| scroll.left), scroll.map(|scroll| scroll.top))))
    }
    /// Scroll the window `window` of the view `view` in the seat. It is no
    /// undo step. The event `view.scrolled` tells a listener at the end of
    /// the turn.
    fn view_scroll_set(_, sh, window: WindowId, view: String, left: f64, top: i64) -> () {
        sh.view_state.borrow_mut().set_scroll(window, &view, Scroll { left, top });
        Ok(())
    }
    /// Give the window `to` of the view `view` the scroll of the window
    /// `from`: a split starts where its window is.
    fn view_scroll_copy(_, sh, view: String, from: WindowId, to: WindowId) -> () {
        sh.view_state.borrow_mut().copy_scroll(&view, from, to);
        Ok(())
    }
    /// Forget the scroll of the window `window` of the view `view`.
    fn view_scroll_forget(_, sh, window: WindowId, view: String) -> () {
        sh.view_state.borrow_mut().forget_scroll(window, &view);
        Ok(())
    }
    /// A Lua listener of the event or pattern `pattern` came (`on`), or the
    /// last one went. The kernel gives the events of the state of the
    /// views (`cursor.moved`, `view.scrolled`) only to listeners.
    /// `paw.on` and `paw.off` call it.
    fn events_listen(_, sh, pattern: String, on: bool) -> () {
        sh.view_state.borrow_mut().listen(&pattern, on);
        Ok(())
    }
}
