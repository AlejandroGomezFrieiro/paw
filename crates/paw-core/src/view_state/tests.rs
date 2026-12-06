use super::*;

fn at(part: Id, tick: i64) -> Cursor {
    Cursor { part: Some(part), tick, want: tick, ..Cursor::default() }
}

fn names(events: &[KernelEvent]) -> Vec<String> {
    events
        .iter()
        .map(|event| match event {
            KernelEvent::CursorMoved(moved) => format!("cursor.moved seat {} part {:?}", moved.seat, moved.part),
            KernelEvent::ViewScrolled(scrolled) => {
                format!("view.scrolled seat {} window {} {} top {}", scrolled.seat, scrolled.window, scrolled.view, scrolled.top)
            }
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_move_with_no_listener_gives_no_event_and_is_not_told_later() {
    let mut states = ViewStates::default();
    states.set_cursor(at(1, 0));
    assert!(states.take_events().is_empty(), "no listener: no event");
    states.listen("cursor.moved", true);
    assert!(states.take_events().is_empty(), "the move before the listener came is not told");
}

#[test]
fn the_moves_of_one_turn_give_one_event_with_the_last_place() {
    let mut states = ViewStates::default();
    states.listen("cursor.moved", true);
    states.set_cursor(at(1, 0));
    states.set_cursor(at(2, 61440));
    let events = states.take_events();
    let [KernelEvent::CursorMoved(moved)] = events.as_slice() else { panic!("one event: {events:?}") };
    assert_eq!((moved.part, moved.beat), (Some(2), 1.0), "the last place, in beats");
    assert!(states.take_events().is_empty(), "told once");
}

#[test]
fn a_move_back_to_where_the_turn_started_gives_no_event() {
    let mut states = ViewStates::default();
    states.listen("cursor.moved", true);
    states.set_cursor(at(1, 0));
    states.take_events();
    states.set_cursor(at(2, 0));
    states.set_cursor(at(1, 0));
    assert!(states.take_events().is_empty());
}

#[test]
fn a_listener_of_the_family_hears_a_move_and_one_of_every_event_does_not() {
    let mut states = ViewStates::default();
    states.listen("cursor.*", true);
    states.set_cursor(at(1, 0));
    assert_eq!(names(&states.take_events()), ["cursor.moved seat 0 part Some(1)"], "cursor.*");
    let mut states = ViewStates::default();
    states.listen("*", true);
    states.set_cursor(at(1, 0));
    assert!(states.take_events().is_empty(), "*");
    let mut states = ViewStates::default();
    states.listen("cursor.moved", true);
    states.listen("cursor.moved", false);
    states.set_cursor(at(1, 0));
    assert!(states.take_events().is_empty(), "the last listener went");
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
    states.set_cursor(at(1, 61440));
    states.enter(3);
    states.set_cursor(at(2, 0));
    states.project_loaded();
    assert_eq!(states.cursor(), Cursor::default(), "seat 3");
    states.enter(0);
    assert_eq!(states.cursor(), Cursor::default(), "the instance");
    assert_eq!(states.closed(), Some(at(1, 61440)), "where the instance was");
}

#[test]
fn a_window_scrolls_on_its_own_and_a_split_starts_where_its_window_is() {
    let mut states = ViewStates::default();
    states.listen("view.scrolled", true);
    states.set_scroll(1, "arrange", Scroll { left: 0.0, top: 1 });
    assert!(states.take_events().is_empty(), "the first scroll of a window is no change");
    states.set_scroll(1, "arrange", Scroll { left: 4.0, top: 3 });
    states.copy_scroll("arrange", 1, 2);
    assert_eq!(states.scroll(2, "arrange"), Some(Scroll { left: 4.0, top: 3 }), "the split");
    assert_eq!(states.scroll(2, "mixer"), None, "another view of the window");
    assert_eq!(names(&states.take_events()), ["view.scrolled seat 0 window 1 arrange top 3"]);
    states.forget_scroll(2, "arrange");
    assert_eq!(states.scroll(2, "arrange"), None, "a window that closed");
}

#[test]
fn a_new_lua_state_has_no_listener() {
    let mut states = ViewStates::default();
    states.listen("cursor.moved", true);
    states.forget_listeners();
    states.set_cursor(at(1, 0));
    assert!(states.take_events().is_empty());
}
