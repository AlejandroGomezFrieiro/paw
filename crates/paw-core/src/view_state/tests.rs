use super::*;

const BEAT: i64 = TPQ as i64;

fn at(part: Id, tick: i64) -> Cursor {
    Cursor { part: Some(part), tick, want: tick, ..Cursor::default() }
}

fn names(events: &[KernelEvent]) -> Vec<String> {
    events
        .iter()
        .map(|event| match event {
            KernelEvent::CursorMoved(moved) => format!("cursor.moved seat {} part {:?} beat {}", moved.seat, moved.part, moved.beat),
            KernelEvent::ViewScrolled(scrolled) => {
                format!("view.scrolled seat {} window {} {} top {}", scrolled.seat, scrolled.window, scrolled.view, scrolled.top)
            }
            other => format!("{other:?}"),
        })
        .collect()
}

/// Each row is the work of one turn, and the events that the turn gives.
/// A second take after a row gives nothing: an event is told once.
#[test]
fn each_turn_of_moves_gives_the_events_its_listeners_hear() {
    type Turn = fn(&mut ViewStates);
    let rows: [(&str, Turn, &[&str]); 8] = [
        ("a move before the listener came is not told later", |s| {
            s.set_cursor(at(1, 0));
            s.take_events();
            s.listen("cursor.moved", true);
        }, &[]),
        ("no listener: no event", |s| {
            s.set_cursor(at(1, 0));
        }, &[]),
        ("the moves of one turn give one event with the last place, in beats", |s| {
            s.listen("cursor.moved", true);
            s.set_cursor(at(1, 0));
            s.set_cursor(at(2, BEAT));
        }, &["cursor.moved seat 0 part Some(2) beat 1"]),
        ("a move back to where the turn started", |s| {
            s.listen("cursor.moved", true);
            s.set_cursor(at(1, 0));
            s.take_events();
            s.set_cursor(at(2, 0));
            s.set_cursor(at(1, 0));
        }, &[]),
        ("a listener of the family", |s| {
            s.listen("cursor.*", true);
            s.set_cursor(at(1, 0));
        }, &["cursor.moved seat 0 part Some(1) beat 0"]),
        ("a listener of every event hears no move", |s| {
            s.listen("*", true);
            s.set_cursor(at(1, 0));
        }, &[]),
        ("the last listener went", |s| {
            s.listen("cursor.moved", true);
            s.listen("cursor.moved", false);
            s.set_cursor(at(1, 0));
        }, &[]),
        ("a new Lua state has no listener", |s| {
            s.listen("cursor.moved", true);
            s.lua_started();
            s.set_cursor(at(1, 0));
        }, &[]),
    ];
    for (what, turn, want) in rows {
        let mut states = ViewStates::default();
        turn(&mut states);
        assert_eq!(names(&states.take_events()), want, "{what}");
        assert!(states.take_events().is_empty(), "{what}: told once");
    }
}

#[test]
fn each_seat_has_its_own_cursor_that_starts_at_the_instances() {
    let mut states = ViewStates::default();
    states.set_cursor(at(1, 0));
    states.enter(5);
    assert_eq!(states.cursor(), at(1, 0), "a new seat starts at the cursor of the instance");
    states.set_cursor(at(2, 0));
    states.enter(0);
    assert_eq!(states.cursor(), at(1, 0), "the move of seat 5 did not move the instance");
    states.close(5);
    states.enter(5);
    assert_eq!(states.cursor(), at(1, 0), "a seat that closed starts again");
}

#[test]
fn another_project_puts_each_cursor_at_its_start_and_keeps_the_instances() {
    let mut states = ViewStates::default();
    states.set_cursor(at(1, BEAT));
    states.enter(3);
    states.set_cursor(at(2, 0));
    states.project_loaded();
    assert_eq!(states.cursor(), Cursor::default(), "seat 3");
    states.enter(0);
    assert_eq!(states.cursor(), Cursor::default(), "the instance");
    assert_eq!(states.closed(), Some(at(1, BEAT)), "where the instance was");
}

#[test]
fn a_window_scrolls_on_its_own_and_a_split_starts_where_its_window_is() {
    let mut states = ViewStates::default();
    let arrange = states.view_id("arrange", Scroll { left: 0.0, top: 1 });
    let mixer = states.view_id("mixer", Scroll::default());
    states.listen("view.scrolled", true);
    assert_eq!(states.scroll(1, arrange), Scroll { left: 0.0, top: 1 }, "the start of the view");
    states.set_scroll(1, arrange, Some(2.0), None);
    assert!(states.take_events().is_empty(), "the first scroll of a window is no change");
    states.set_scroll(1, arrange, None, Some(3));
    assert_eq!(states.scroll(1, arrange), Scroll { left: 2.0, top: 3 }, "one side keeps its value");
    states.copy_scroll(arrange, 1, 2);
    assert_eq!(states.scroll(2, arrange), Scroll { left: 2.0, top: 3 }, "the split");
    assert_eq!(states.scroll(2, mixer), Scroll::default(), "another view of the window");
    assert_eq!(names(&states.take_events()), ["view.scrolled seat 0 window 1 arrange top 3"]);
    states.forget_scroll(2, arrange);
    assert_eq!(states.scroll(2, arrange), Scroll { left: 0.0, top: 1 }, "a window that closed");
}

#[test]
fn a_new_lua_state_forgets_the_windows_and_the_seats_and_keeps_the_cursor() {
    let mut states = ViewStates::default();
    let arrange = states.view_id("arrange", Scroll::default());
    states.set_cursor(at(1, BEAT));
    states.set_scroll(1, arrange, Some(8.0), Some(2));
    states.enter(4);
    states.set_cursor(at(2, 0));
    states.lua_started();
    assert_eq!(states.cursor(), at(1, BEAT), "the cursor of the instance");
    assert_eq!(states.scroll(1, arrange), Scroll::default(), "window 1 of the old layout");
    assert_eq!(states.seats.keys().copied().collect::<Vec<_>>(), [0], "the seat of the old Lua state");
}

/// Each row changes the state once after a first read, and says whether
/// Lua must read the state again: the copy of Lua is good while
/// `view_revision` stays.
#[test]
fn the_view_revision_goes_up_at_each_change_that_a_read_sees() {
    type Change = fn(&mut ViewStates, ViewId);
    let rows: [(&str, Change, bool); 13] = [
        ("a move of the cursor", |s, _| _ = s.set_cursor(at(2, 0)), true),
        ("the cursor where it is", |s, _| _ = s.set_cursor(at(1, 0)), false),
        ("a scroll", |s, view| s.set_scroll(1, view, Some(4.0), None), true),
        ("a scroll to where the window is", |s, view| s.set_scroll(1, view, Some(2.0), None), false),
        ("a split of a window", |s, view| s.copy_scroll(view, 1, 2), true),
        ("a window that closed", |s, view| s.forget_scroll(1, view), true),
        ("a view that starts at another scroll", |s, _| _ = s.view_id("arrange", Scroll { left: 1.0, top: 0 }), true),
        ("a zoom", |s, _| s.set_zoom(1, VZoom { key_rows: Some(3), ..VZoom::default() }), true),
        ("the zoom that the window has", |s, _| s.set_zoom(1, VZoom { key_rows: Some(2), ..VZoom::default() }), false),
        ("another seat", |s, _| s.enter(7), true),
        ("the seat of the turn again", |s, _| s.enter(0), false),
        ("another project", |s, _| s.project_loaded(), true),
        ("a new Lua state", |s, _| s.lua_started(), true),
    ];
    for (what, change, seen) in rows {
        let mut states = ViewStates::default();
        let view = states.view_id("arrange", Scroll::default());
        states.set_cursor(at(1, 0));
        states.set_scroll(1, view, Some(2.0), None);
        states.set_zoom(1, VZoom { key_rows: Some(2), ..VZoom::default() });
        let before = states.view_revision();
        change(&mut states, view);
        assert_eq!(states.view_revision() != before, seen, "{what}");
    }
}

#[test]
fn a_zoom_belongs_to_one_window_of_one_seat() {
    let mut states = ViewStates::default();
    let taller = VZoom { part_rows: Some(4), ..VZoom::default() };
    states.set_zoom(1, taller.clone());
    assert_eq!(states.zoom(2), None, "another window");
    states.enter(3);
    assert_eq!(states.zoom(1), Some(&taller), "a new seat has the windows of the instance");
    states.set_zoom(1, VZoom::default());
    assert_eq!(states.zoom(1), None, "a zoom with no field: as the options say");
    states.enter(0);
    assert_eq!(states.zoom(1), Some(&taller), "the zoom of seat 3 did not change the instance");
    states.project_loaded();
    assert_eq!(states.zoom(1), None, "another project");
}
