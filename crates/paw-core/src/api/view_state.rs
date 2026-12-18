//! `paw.api`: the state of the views of each seat that the kernel keeps
//! (`crate::view_state`): the edit cursor, the scroll of each window, the
//! selection, the automatic marks, and the events of their changes that
//! Lua listens for.

use crate::keymap::Mode;
use crate::model::Id;
use crate::view_state::{
    AutoMark, AutoName, AutoPlace, Cursor, MemberSplice, SelectionHead, SelectionPlace, Scroll, SeatId, SelectionSet, ViewCursor, ViewId, WindowId,
};

use super::Shared;
use super::calls::ViewRead;
use super::typed::{Data, Many};

/// The part of the cursor that the engine plays MIDI input on, when the
/// cursor of the instance moved to another part: none on the master.
fn follow_cursor(sh: &Shared, before: Option<Id>, now: Option<Id>) {
    let mut session = sh.session.borrow_mut();
    let master = session.doc.project.master.id();
    if before != now {
        session.set_follow(now.filter(|&part| part != master));
    }
}

/// Put the edit cursor of the seat whose turn it is at `cursor`, and give
/// MIDI input to its part while the engine follows the cursor. Gives
/// whether the cursor moved.
pub(crate) fn put_cursor(sh: &Shared, cursor: Cursor) -> bool {
    let (seat, before, moved) = {
        let mut states = sh.view_state.borrow_mut();
        let before = states.cursor().part;
        let moved = states.set_cursor(cursor);
        (states.seat(), before, moved)
    };
    if moved && seat == 0 && sh.view_state.borrow().follows() {
        follow_cursor(sh, before, cursor.part);
    }
    moved
}

functions! {
    /// The window `window` of the seat closed for good: the kernel forgets
    /// what it kept of it, its row maps, its scrolls, its state of the
    /// piano roll and of the mixer, its surface and what the painter drew
    /// of it.
    fn window_closed(_, sh, window: WindowId) -> () {
        sh.window_closed(window);
        Ok(())
    }
    /// The seat `seat` closed: the kernel forgets the state of its views,
    /// its windows, its picker, its prompt, its keys and its row maps.
    fn seat_closed(_, sh, seat: SeatId) -> () {
        sh.seat_closed(seat);
        Ok(())
    }
    /// The edit cursor of the seat: its part, its tick, the tick that the
    /// last move of time asked for, and the automation lane, the take lane
    /// and the clip lane rows it is on.
    fn cursor_get(_, sh) -> Many<(Option<Id>, i64, i64, Option<Id>, Option<u32>, Option<Id>)> {
        sh.calls.read(ViewRead::Cursor);
        let cursor = sh.view_state.borrow().cursor();
        Ok(Many((cursor.part, cursor.tick, cursor.want, cursor.lane, cursor.take, cursor.source)))
    }
    /// Put the edit cursor of the seat at `cursor`. It is no undo step.
    /// The event `cursor.moved` tells a listener at the end of the turn.
    /// While the engine follows the cursor (`cursor_follow`), a move of the
    /// cursor of the instance to another part plays MIDI input on that
    /// part. Gives `view_revision` before and after the move.
    fn cursor_set(_, sh, cursor: Data<Cursor>) -> Many<(u64, u64)> {
        let before = sh.view_state.borrow().view_revision();
        put_cursor(&sh, cursor.0);
        Ok(Many((before, sh.view_state.borrow().view_revision())))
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
    /// A number that goes up at each change of what `cursor_get`,
    /// `view_scroll`, `view_zoom` or `beat_columns` gives: a change of a
    /// cursor, a scroll, a vertical zoom or a horizontal zoom of any seat,
    /// a change of the seat of the turn, another project and a new Lua
    /// state, and a change of the mode of the keymap of any seat. Lua
    /// keeps what it read until it changes.
    fn view_revision(_, sh) -> u64 {
        Ok(sh.view_state.borrow().view_revision())
    }
    /// The mode of the keymap of the seat: "n", "x", "o", "i" or "c".
    fn mode_get(_, sh) -> Mode {
        Ok(sh.view_state.borrow().mode())
    }
    /// Put the seat in the mode `mode` of the keymap. Lua sends
    /// `mode.changed` for its own change: the kernel does not send it
    /// again. Gives `view_revision` before and after the change.
    fn mode_set(_, sh, mode: Data<Mode>) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_mode_from_lua(mode.0);
        Ok(Many((before, states.view_revision())))
    }
    /// The number of the view `view`, whose windows have a scroll and
    /// start at `left` and `top`. The other calls of the scroll take it.
    fn view_scroll_id(_, sh, view: String, left: f64, top: i64) -> ViewId {
        Ok(sh.view_state.borrow_mut().view_id(&view, Scroll { left, top }))
    }
    /// The scroll of the window `window` of the view `view` in the seat:
    /// its `left` and its `top`. Window 0 is the view while no window shows
    /// it. Before the first scroll, the start that `view_scroll_id` gave.
    fn view_scroll(_, sh, window: WindowId, view: ViewId) -> Many<(f64, i64)> {
        sh.calls.read(ViewRead::Scroll);
        let scroll = sh.view_state.borrow().scroll(window, view);
        Ok(Many((scroll.left, scroll.top)))
    }
    /// Scroll the window `window` of the view `view` in the seat. A side
    /// that is nil keeps its value. It is no undo step. The event
    /// `view.scrolled` tells a listener at the end of the turn. Gives the
    /// scroll after it, its `left` and its `top`, and `view_revision`
    /// before and after it.
    fn view_scroll_set(_, sh, window: WindowId, view: ViewId, left: Option<f64>, top: Option<i64>) -> Many<(f64, i64, u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_scroll(window, view, left, top);
        let scroll = states.scroll(window, view);
        Ok(Many((scroll.left, scroll.top, before, states.view_revision())))
    }
    /// Give the window `to` of the view `view` the scroll of the window
    /// `from`: a split starts where its window is.
    fn view_scroll_copy(_, sh, view: ViewId, from: WindowId, to: WindowId) -> () {
        sh.view_state.borrow_mut().copy_scroll(view, from, to);
        Ok(())
    }
    /// Forget the scroll of the window `window` of the view `view`.
    fn view_scroll_forget(_, sh, window: WindowId, view: ViewId) -> () {
        sh.view_state.borrow_mut().forget_scroll(window, view);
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
    /// A Lua listener of the event or pattern `pattern` that hears only
    /// the payloads whose `name` is `name` came (`on`), or the last one
    /// went. `name` can hold one `*`, which stands for any text. The kernel
    /// gives `option.changed` of a zoom of a key only to a listener that
    /// hears `zoom`. `paw.on` with `names`, `paw.events.hear` and `paw.off`
    /// call it.
    fn events_listen_name(_, sh, pattern: String, name: String, on: bool) -> () {
        sh.view_state.borrow_mut().listen_name(&pattern, &name, on);
        Ok(())
    }
    /// The open set of the selection of the seat, when `place` holds it.
    fn selection_open(_, sh, place: Data<SelectionPlace>) -> Option<SelectionSet> {
        let Data(place) = place;
        Ok(sh.view_state.borrow().selections().and_then(|sets| sets.open_at(&place)).cloned())
    }
    /// Make `set` the open set of the selection of the seat, in `place`. A
    /// nil `set` closes the open set without keeping it, when `place` holds
    /// it. It is no undo step. The event `selection.changed` tells a
    /// listener at the end of the turn. Gives the revision of the sets.
    fn selection_put(_, sh, place: Data<SelectionPlace>, set: Option<Data<SelectionSet>>) -> u64 {
        let Data(place) = place;
        let (_, revision) = sh.view_state.borrow_mut().change_selections(|sets| match set {
            Some(Data(set)) => sets.open(place, set),
            None => {
                sets.clear(&place);
            }
        });
        Ok(revision)
    }
    /// Change the open set of the selection of the seat in `place`, without
    /// sending all its members: first its members by `splice` (nil leaves
    /// them), then all but its members to `head`. An error when `place`
    /// holds no open set, or when the members of `splice` are not in it.
    /// It is no undo step. Gives the revision of the sets.
    fn selection_change(_, sh, place: Data<SelectionPlace>, head: Data<SelectionHead>, splice: Option<Data<MemberSplice>>) -> u64 {
        let (Data(place), Data(head)) = (place, head);
        let (changed, revision) =
            sh.view_state.borrow_mut().change_selections(|sets| sets.change(&place, head, splice.map(|Data(splice)| splice)));
        changed.map_err(|err| mlua::Error::runtime(err.to_string()))?;
        Ok(revision)
    }
    /// Keep the open set of the selection of `place` in the seat as its
    /// last set too, for `gv` after a key that puts another set in its
    /// place. Gives the revision of the sets.
    fn selection_keep(_, sh, place: Data<SelectionPlace>) -> u64 {
        let Data(place) = place;
        let (_, revision) = sh.view_state.borrow_mut().change_selections(|sets| sets.keep(&place));
        Ok(revision)
    }
    /// Close the open set of the selection of the seat. When `view` is the
    /// view of the set, the set becomes the last set of its place, for
    /// `gv`, with the cursor of the view (`row`, `col`). Else it stays only
    /// when no range grows. Gives the column of the fixed end of the range
    /// that grew, whether the set became the last set of its place, and the
    /// revision of the sets.
    fn selection_close(_, sh, view: Option<String>, row: Option<f64>, col: Option<f64>) -> Many<(Option<f64>, bool, u64)> {
        let cursor = view.as_deref().zip(row.zip(col)).map(|(view, (row, col))| ViewCursor { view, row, col });
        let (closed, revision) = sh.view_state.borrow_mut().change_selections(|sets| sets.close(cursor));
        Ok(Many((closed.fixed, closed.kept, revision)))
    }
    /// Open the last set of the selection of `place` in the seat again,
    /// with all but its members from `head`, without sending its members.
    /// With `swap`, the open set of `place` becomes its last set, as `gv`
    /// in visual mode does. An error when `place` has no last set. Gives the
    /// revision of the sets.
    fn selection_restore(_, sh, place: Data<SelectionPlace>, head: Data<SelectionHead>, swap: bool) -> u64 {
        let (Data(place), Data(head)) = (place, head);
        let (restored, revision) = sh.view_state.borrow_mut().change_selections(|sets| sets.restore(&place, head, swap));
        if !restored {
            return Err(mlua::Error::runtime("no last set in this place"));
        }
        Ok(revision)
    }
    /// The last set of the selection of `place` in the seat, for `gv`.
    fn selection_last(_, sh, place: Data<SelectionPlace>) -> Option<SelectionSet> {
        let Data(place) = place;
        Ok(sh.view_state.borrow().selections().and_then(|sets| sets.last(&place)).cloned())
    }
    /// Make `set` the last set of `place` in the seat, or forget it when
    /// `set` is nil. Gives the revision of the sets.
    fn selection_last_put(_, sh, place: Data<SelectionPlace>, set: Option<Data<SelectionSet>>) -> u64 {
        let Data(place) = place;
        let (_, revision) = sh.view_state.borrow_mut().change_selections(|sets| sets.set_last(place, set.map(|Data(set)| set)));
        Ok(revision)
    }
    /// Keep where the keys left the cursor of the view (`row`, `col`) in
    /// the open set, while a range of it grows: a listener of
    /// `selection.changed` hears that the range grew. Gives the revision of
    /// the sets.
    fn selection_follow(_, sh, row: f64, col: f64) -> u64 {
        let (_, revision) = sh.view_state.borrow_mut().change_selections(|sets| sets.follow(row, col));
        Ok(revision)
    }
    /// A number that goes up at each change of the sets of a selection and
    /// at each change of seat.
    fn selection_revision(_, sh) -> u64 {
        Ok(sh.view_state.borrow().selection_revision())
    }
    /// Put the automatic mark `name` of the timeline `nest` (nil for the
    /// song) of the seat at `beat`, with the part `part`. It is no undo
    /// step, and the project does not keep it.
    fn mark_auto_set(_, sh, nest: Option<Id>, name: Data<AutoName>, beat: f64, part: Option<Id>) -> () {
        let Data(name) = name;
        sh.view_state.borrow_mut().marks_mut().set(nest, name, AutoPlace { beat, part });
        Ok(())
    }
    /// The place of the automatic mark `name` of the timeline `nest` (nil
    /// for the song) of the seat, or nil.
    fn mark_auto(_, sh, nest: Option<Id>, name: Data<AutoName>) -> Option<AutoPlace> {
        let Data(name) = name;
        Ok(sh.view_state.borrow().marks().and_then(|marks| marks.get(nest, name)))
    }
    /// Each automatic mark of each timeline of the seat.
    fn marks_auto(_, sh) -> Vec<AutoMark> {
        Ok(sh.view_state.borrow().marks().map(|marks| marks.all()).unwrap_or_default())
    }
    /// Put `marks` in place of each automatic mark of the seat.
    fn marks_auto_replace(_, sh, marks: Data<Vec<AutoMark>>) -> () {
        let Data(marks) = marks;
        sh.view_state.borrow_mut().marks_mut().replace(&marks);
        Ok(())
    }
}
