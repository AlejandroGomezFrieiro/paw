use super::*;
use crate::closing::Closing;
use super::folds::Fold;
use super::ScopeKind;

const BEAT: i64 = TPQ as i64;

fn at(part: Id, tick: i64) -> Cursor {
    Cursor { part: Some(part), tick, want: tick, ..Cursor::default() }
}

fn ranges(view: &str) -> SelectionSet {
    SelectionSet {
        view: Some(view.to_owned()),
        family: selection::SelectionFamily::Ranges,
        kind: None,
        members: Vec::new(),
        primary: None,
        grow: Some(selection::SelectionGrow { shape: selection::GrowShape::Time, row: 0.0, col: 0.0 }),
        made: None,
        row: None,
        col: None,
    }
}

fn head_of(set: &SelectionSet) -> SelectionHead {
    SelectionHead {
        view: set.view.clone(),
        family: set.family,
        kind: set.kind.clone(),
        primary: set.primary,
        grow: set.grow,
        made: set.made.clone(),
        row: set.row,
        col: set.col,
    }
}

fn clip_member(id: i64) -> selection::SelectionMember {
    selection::SelectionMember {
        region: selection::GridRegion { view: None, kind: None, r0: None, r1: None, c0: None, c1: None, made: None },
        thing: Some(selection::ObjectRef { kind: "clip".to_owned(), id, owner: None }),
    }
}

fn open(states: &mut ViewStates, window: WindowId) {
    states.change_selections(|sets| sets.open(SelectionPlace::Window(window), ranges("arrange")));
}

fn names(events: &[KernelEvent]) -> Vec<String> {
    events
        .iter()
        .map(|event| match event {
            KernelEvent::CursorMoved(moved) => format!("cursor.moved seat {} part {:?} beat {}", moved.seat, moved.part, moved.beat),
            KernelEvent::ViewScrolled(scrolled) => {
                format!("view.scrolled seat {} window {} {} top {}", scrolled.seat, scrolled.window, scrolled.view, scrolled.top)
            }
            KernelEvent::SelectionChanged(changed) => format!(
                "selection.changed seat {} window {:?} {:?} {:?} count {}",
                changed.seat, changed.window, changed.view, changed.family, changed.count
            ),
            KernelEvent::OptionChanged(changed) => format!("option.changed {} {} from {}", changed.name, changed.value, changed.old),
            KernelEvent::ModeChanged(changed) => format!("mode.changed seat {} {:?} from {:?}", changed.seat, changed.mode, changed.old),
            KernelEvent::ScopeChanged(changed) => format!("seat {} window {} levels {}", changed.seat, changed.window, changed.levels.len()),
            other => format!("{other:?}"),
        })
        .collect()
}

/// The work of one turn.
pub(super) type Turn = fn(&mut ViewStates);

/// Each row is the work of one turn, and the events that the turn gives.
/// A second take after a row gives nothing: an event is told once.
pub(super) fn check_turns(rows: &[(&str, Turn, &[&str])]) {
    for &(what, turn, want) in rows {
        let mut states = ViewStates::default();
        turn(&mut states);
        assert_eq!(names(&states.take_events()), want, "{what}");
        assert!(states.take_events().is_empty(), "{what}: told once");
    }
}

#[test]
fn each_turn_of_moves_gives_the_events_its_listeners_hear() {
    check_turns(&[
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
        ("a set opened with no listener", |s| {
            open(s, 1);
        }, &[]),
        ("a set opened: one event with the members and the range that grows", |s| {
            s.listen("selection.changed", true);
            open(s, 1);
            s.change_selections(|sets| sets.follow(2.0, 4.0));
        }, &["selection.changed seat 0 window Some(1) Some(\"arrange\") Some(\"ranges\") count 1"]),
        ("a set opened and closed in one turn", |s| {
            s.listen("selection.changed", true);
            open(s, 1);
            s.change_selections(|sets| sets.close(None));
        }, &[]),
        ("a set that closed after a turn", |s| {
            s.listen("selection.changed", true);
            open(s, 1);
            s.take_events();
            s.change_selections(|sets| sets.close(None));
        }, &["selection.changed seat 0 window Some(1) Some(\"arrange\") None count 0"]),
        ("the cursor moved while a range grows", |s| {
            s.listen("selection.*", true);
            open(s, 1);
            s.take_events();
            s.change_selections(|sets| sets.follow(1.0, 0.0));
        }, &["selection.changed seat 0 window Some(1) Some(\"arrange\") Some(\"ranges\") count 1"]),
        ("a change of all but the members after a turn", |s| {
            s.listen("selection.changed", true);
            open(s, 1);
            s.take_events();
            let head = SelectionHead { row: Some(3.0), ..head_of(&ranges("arrange")) };
            s.change_selections(|sets| sets.change(&SelectionPlace::Window(1), head, None)).0.expect("the set is open");
        }, &["selection.changed seat 0 window Some(1) Some(\"arrange\") Some(\"ranges\") count 1"]),
        ("the kernel changed the mode", |s| {
            s.listen("mode.changed", true);
            s.set_mode(Mode::Visual);
        }, &["mode.changed seat 0 Visual from Normal"]),
        ("Lua changed the mode and told it itself", |s| {
            s.listen("mode.changed", true);
            s.set_mode_from_lua(Mode::Insert);
        }, &[]),
        ("the kernel changed the mode and back in one turn", |s| {
            s.listen("mode.changed", true);
            s.set_mode(Mode::Visual);
            s.set_mode(Mode::Normal);
        }, &[]),
    ]);
}

#[test]
fn a_zoom_of_the_kernel_goes_to_the_listeners_of_option_changed_that_hear_it() {
    check_turns(&[
        ("a zoom and a listener of every option", |s| {
            s.listen("option.changed", true);
            s.set_columns(BeatColumns::new(4.0));
        }, &["option.changed zoom 4 from 2"]),
        ("a zoom and a listener of other options", |s| {
            s.listen_name("option.changed", "ascii", true);
            s.listen_name("option.changed", "*_width", true);
            s.set_columns(BeatColumns::new(4.0));
        }, &[]),
        ("a zoom and a listener that names it", |s| {
            s.listen_name("option.changed", "zoom", true);
            s.set_columns(BeatColumns::new(4.0));
        }, &["option.changed zoom 4 from 2"]),
        ("a zoom and a listener of the family with a name around a star", |s| {
            s.listen_name("option.*", "z*m", true);
            s.set_columns(BeatColumns::new(4.0));
        }, &["option.changed zoom 4 from 2"]),
        ("a zoom and a name whose second star is a plain character", |s| {
            s.listen_name("option.changed", "z*o*", true);
            s.set_columns(BeatColumns::new(4.0));
        }, &[]),
        ("a zoom after the last listener that named it went", |s| {
            s.listen_name("option.changed", "zoom", true);
            s.listen_name("option.changed", "zoom", false);
            s.set_columns(BeatColumns::new(4.0));
        }, &[]),
    ]);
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
    states.close_seat(5);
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

/// A window of the roll on the clip `clip`, with the cursor on `pitch`
/// and its rows folded by `zM` when `folded`.
fn roll_on(clip: Id, pitch: i64, folded: bool) -> RollWindow {
    let folds = folded.then(|| roll::PitchFolds { mode: roll::FoldMode::Bare, hidden: vec![61, 59] });
    RollWindow { clip: Some(clip), pitch, folds, ..RollWindow::default() }
}

#[test]
fn each_window_of_the_roll_in_each_seat_keeps_its_own_state() {
    let mut states = ViewStates::default();
    states.set_roll(1, roll_on(7, 64, true));
    states.set_roll(2, roll_on(8, 50, false));
    states.enter(3);
    assert_eq!(*states.roll(1), RollWindow::default(), "window 1 of another seat starts at the start");
    states.set_roll(1, roll_on(9, 40, false));
    states.enter(0);
    assert_eq!(states.roll(1).pitch, 64, "the instance keeps its own cursor");
    states.copy_roll(1, 2);
    assert_eq!(*states.roll(2), roll_on(7, 64, false), "the split takes the clip and the cursor, and keeps its own folds");
    states.forget_roll(1);
    assert_eq!(*states.roll(1), RollWindow::default(), "a window that closed");
    states.close_seat(3);
    states.enter(3);
    assert_eq!(*states.roll(1), RollWindow::default(), "a seat that closed");
    states.lua_started();
    assert_eq!(*states.roll(2), RollWindow::default(), "a new Lua state");
}

/// Window 1 with the group 3 folded into its row, and two levels of
/// regions open.
fn kit_folded() -> WindowFolds {
    let kit = Fold { kind: ScopeKind::Group, id: Some(3), parts: None, from: None, to: None, name: None, closed: Some(true) };
    WindowFolds { folds: vec![kit], level: Some(2) }
}

/// Each row is an event, and whether the folds of window 1, the open lanes
/// of part 3 and the row 4 open in place stay after it.
#[test]
fn the_folds_stay_with_the_windows_and_the_open_rows_with_the_instance() {
    type Event = fn(&mut ViewStates);
    let rows: [(&str, Event, [bool; 3]); 3] = [
        ("a new seat, with copies of the windows", |s| s.enter(5), [true, true, true]),
        ("another project", ViewStates::project_loaded, [false, true, true]),
        ("a new Lua state", ViewStates::lua_started, [false, true, false]),
    ];
    for (what, event, want) in rows {
        let mut states = ViewStates::default();
        states.set_folds(1, kit_folded());
        states.set_open(OpenKind::Lanes, 3, true);
        states.set_in_place(4, Some(10));
        event(&mut states);
        let kept = [
            states.folds(1) == Some(&kit_folded()),
            states.open_rows().lanes.contains(&3),
            states.open_rows().in_place.get(&4) == Some(&10),
        ];
        assert_eq!(kept, want, "{what}");
    }
}

/// Each row changes the state once after a first read, and says whether
/// Lua must read the state again: the copy of Lua is good while
/// `view_revision` stays.
#[test]
fn the_view_revision_goes_up_at_each_change_that_a_read_sees() {
    type Change = fn(&mut ViewStates, ViewId);
    let rows: [(&str, Change, bool); 21] = [
        ("a move of the cursor", |s, _| _ = s.set_cursor(at(2, 0)), true),
        ("the cursor where it is", |s, _| _ = s.set_cursor(at(1, 0)), false),
        ("a scroll", |s, view| s.set_scroll(1, view, Some(4.0), None), true),
        ("a scroll to where the window is", |s, view| s.set_scroll(1, view, Some(2.0), None), false),
        ("a split of a window", |s, view| s.copy_scroll(view, 1, 2), true),
        ("a window that closed", |s, view| s.forget_scroll(1, view), true),
        ("a view that starts at another scroll", |s, _| _ = s.view_id("arrange", Scroll { left: 1.0, top: 0 }), true),
        ("a zoom", |s, _| s.set_zoom(1, VZoom { key_rows: Some(3), ..VZoom::default() }), true),
        ("the zoom that the window has", |s, _| s.set_zoom(1, VZoom { key_rows: Some(2), ..VZoom::default() }), false),
        ("a horizontal zoom", |s, _| s.set_columns(BeatColumns::new(4.0)), true),
        ("the horizontal zoom that the seat has", |s, _| s.set_columns(BeatColumns::default()), false),
        ("a fold", |s, _| s.set_folds(1, WindowFolds::default()), true),
        ("the folds that the window has", |s, _| s.set_folds(1, kit_folded()), false),
        ("lanes that open", |s, _| s.set_open(OpenKind::Takes, 3, true), true),
        ("lanes that are open", |s, _| s.set_open(OpenKind::Lanes, 3, true), false),
        ("a row that closes in place", |s, _| s.set_in_place(4, None), true),
        ("a row open in place", |s, _| s.set_in_place(4, Some(10)), false),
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
        states.set_folds(1, kit_folded());
        states.set_open(OpenKind::Lanes, 3, true);
        states.set_in_place(4, Some(10));
        let before = states.view_revision();
        change(&mut states, view);
        assert_eq!(states.view_revision() != before, seen, "{what}");
    }
}

#[test]
fn a_closed_set_is_kept_for_gv_only_in_its_view_or_with_no_range_that_grows() {
    type Close = fn(&mut Selections) -> selection::Closed;
    type KeptCursor = Option<(Option<f64>, Option<f64>)>;
    let rows: [(&str, Close, Option<f64>, KeptCursor); 3] = [
        ("in its view: kept with the cursor", |sets| sets.close(Some(ViewCursor { view: "arrange", row: 2.0, col: 8.0 })), Some(0.0), Some((Some(2.0), Some(8.0)))),
        ("in another view: a range grows, so it goes", |sets| sets.close(Some(ViewCursor { view: "mixer", row: 2.0, col: 8.0 })), None, None),
        ("with no cursor: the same", |sets| sets.close(None), None, None),
    ];
    for (what, close, fixed, last) in rows {
        let mut states = ViewStates::default();
        open(&mut states, 1);
        let (got, _) = states.change_selections(close);
        assert_eq!(got, selection::Closed { fixed, kept: last.is_some() }, "{what}: the fixed end, and whether it is kept");
        let sets = states.selections().expect("the instance has sets");
        assert!(sets.open_at(&SelectionPlace::Window(1)).is_none(), "{what}: the set closed");
        assert_eq!(sets.last(&SelectionPlace::Window(1)).map(|set| (set.row, set.col)), last, "{what}: the last set");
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

#[test]
fn a_horizontal_zoom_belongs_to_one_seat_until_a_new_lua_state() {
    let mut states = ViewStates::default();
    states.set_columns(BeatColumns::new(8.0));
    states.enter(3);
    assert_eq!(states.columns(), BeatColumns::new(8.0), "a new seat starts with the zoom of the instance");
    states.set_columns(BeatColumns::new(1.0));
    states.enter(0);
    assert_eq!(states.columns(), BeatColumns::new(8.0), "the zoom of seat 3 did not change the instance");
    states.project_loaded();
    assert_eq!(states.columns(), BeatColumns::new(8.0), "another project keeps it, as an option");
    states.lua_started();
    assert_eq!(states.columns(), BeatColumns::default(), "a new Lua state starts its options again");
}

#[test]
fn the_columns_of_a_beat_stay_in_their_range() {
    let rows = [
        ("in the range", BeatColumns::new(3.0), 3.0),
        ("too narrow", BeatColumns::new(0.01), BeatColumns::MIN),
        ("too wide", BeatColumns::new(1000.0), BeatColumns::MAX),
        ("no number", BeatColumns::new(f64::NAN), BeatColumns::DEFAULT),
        ("zi at the widest", BeatColumns::new(48.0).times(2.0), BeatColumns::MAX),
    ];
    for (what, columns, want) in rows {
        assert_eq!(columns, BeatColumns::new(want), "{what}");
    }
}

#[test]
fn a_splice_changes_the_members_of_the_open_set_or_nothing() {
    use selection::ChangeError;
    let splice = |at, remove, insert: &[i64]| Some(MemberSplice { at, remove, insert: insert.iter().copied().map(clip_member).collect() });
    type Row = (&'static str, SelectionPlace, Option<MemberSplice>, Result<(), ChangeError>, [i64; 4]);
    let rows: [Row; 6] = [
        ("no splice keeps the members", SelectionPlace::Window(1), None, Ok(()), [1, 2, 3, 0]),
        ("one goes", SelectionPlace::Window(1), splice(2, 1, &[]), Ok(()), [1, 3, 0, 0]),
        ("one comes first", SelectionPlace::Window(1), splice(1, 0, &[9]), Ok(()), [9, 1, 2, 3]),
        ("one comes last", SelectionPlace::Window(1), splice(4, 0, &[9]), Ok(()), [1, 2, 3, 9]),
        ("past the end", SelectionPlace::Window(1), splice(3, 2, &[]), Err(ChangeError::OutOfSet { at: 3, end: 4, len: 3 }), [1, 2, 3, 0]),
        ("another place", SelectionPlace::Window(2), splice(1, 1, &[]), Err(ChangeError::NotOpen), [1, 2, 3, 0]),
    ];
    for (what, place, splice, result, want) in rows {
        let mut set = SelectionSet { members: [1, 2, 3].map(clip_member).to_vec(), grow: None, ..ranges("arrange") };
        set.family = selection::SelectionFamily::Objects;
        let mut sets = Selections::default();
        sets.open(SelectionPlace::Window(1), set.clone());
        let head = SelectionHead { primary: Some(1), ..head_of(&set) };
        assert_eq!(sets.change(&place, head, splice), result, "{what}");
        let open = sets.open_at(&SelectionPlace::Window(1)).expect("the set stays open");
        let ids: Vec<i64> = open.members.iter().filter_map(|m| m.thing.as_ref().map(|thing| thing.id)).collect();
        assert_eq!(ids, want.into_iter().filter(|&id| id != 0).collect::<Vec<_>>(), "{what}: the members");
        assert_eq!(open.primary, result.is_ok().then_some(1), "{what}: the head only with the change");
    }
}

/// A new Lua state numbers its windows again, and another project has
/// none of the things of a set.
#[test]
fn a_set_goes_when_its_place_or_its_things_go() {
    type Event = fn(&mut ViewStates);
    let rows: [(&str, Event, SelectionPlace, bool); 3] = [
        ("a new Lua state: the set of a window", ViewStates::lua_started, SelectionPlace::Window(1), false),
        ("a new Lua state: the set of a clip", ViewStates::lua_started, SelectionPlace::Clip(7), true),
        ("another project: the set of a clip", ViewStates::project_loaded, SelectionPlace::Clip(7), false),
    ];
    for (what, event, place, kept) in rows {
        let mut states = ViewStates::default();
        states.change_selections(|sets| sets.set_last(place.clone(), Some(ranges("arrange"))));
        event(&mut states);
        assert_eq!(states.selections().expect("the instance has sets").last(&place).is_some(), kept, "{what}");
    }
}

#[test]
fn the_view_state_of_a_seat_is_not_the_state_of_another() {
    let mut states = ViewStates::default();
    open(&mut states, 1);
    states.marks_mut().set(None, AutoName::ChangeStart, AutoPlace { beat: 4.0, part: Some(2) });
    let before = states.selection_revision();
    states.enter(5);
    assert_ne!(states.selection_revision(), before, "a change of seat is a change of the sets that Lua read");
    assert!(states.selections().expect("seat 5").open_at(&SelectionPlace::Window(1)).is_none(), "seat 5 has no set open");
    assert_eq!(states.marks().expect("seat 5").get(None, AutoName::ChangeStart), None, "seat 5 has no mark");
    states.enter(0);
    assert_eq!(
        states.marks().expect("the instance").get(None, AutoName::ChangeStart),
        Some(AutoPlace { beat: 4.0, part: Some(2) }),
        "the mark of the instance"
    );
}

/// The view with the keys at row `row` and beat `col` of the arrange view,
/// in window 1, on part 7.
fn arrange_at(row: f64, col: f64) -> VisualAt<'static> {
    VisualAt { place: SelectionPlace::Window(1), cursor: ViewCursor { view: "arrange", row, col }, nest: None, part: Some(7) }
}

/// What visual mode left: the mode, the open set as its shape and its two
/// ends, and the marks `<` and `>`.
type Left = (Mode, Option<(selection::GrowShape, (f64, f64), (Option<f64>, Option<f64>))>, Option<(f64, f64)>);

fn visual_left(states: &ViewStates) -> Left {
    let open = states.selections().and_then(|sets| sets.open_at(&SelectionPlace::Window(1)));
    let open = open.and_then(|set| set.grow.map(|grow| (grow.shape, (grow.row, grow.col), (set.row, set.col))));
    let marks = states.marks().expect("the instance has marks");
    let mark = |name| marks.get(None, name).map(|place: AutoPlace| place.beat);
    let marks = mark(AutoName::SelectionStart).zip(mark(AutoName::SelectionEnd));
    (states.mode(), open, marks)
}

#[test]
fn the_keys_of_visual_mode_change_the_mode_and_the_set_together() {
    use selection::GrowShape::{Rows, Time};
    type Keys = fn(&mut ViewStates);
    let rows: [(&str, Keys, Left); 6] = [
        ("v starts a range at the cursor", |s| s.visual_start(Time, &arrange_at(2.0, 4.0)), (Mode::Visual, Some((Time, (2.0, 4.0), (None, None))), None)),
        ("V after v gives the range whole rows", |s| {
            s.visual_start(Time, &arrange_at(2.0, 4.0));
            s.visual_start(Rows, &arrange_at(3.0, 1.0));
        }, (Mode::Visual, Some((Rows, (2.0, 4.0), (None, None))), None)),
        ("a motion moves the end that grows", |s| {
            s.visual_start(Time, &arrange_at(2.0, 4.0));
            s.visual_follow(arrange_at(4.0, 6.0).cursor);
        }, (Mode::Visual, Some((Time, (2.0, 4.0), (Some(4.0), Some(6.0)))), None)),
        ("Esc stops it and puts < and > at the two ends", |s| {
            s.visual_start(Time, &arrange_at(2.0, 4.0));
            s.visual_stop(&arrange_at(4.0, 1.0));
        }, (Mode::Normal, None, Some((1.0, 4.0)))),
        ("v again stops it", |s| {
            s.visual_start(Time, &arrange_at(2.0, 4.0));
            s.visual_start(Time, &arrange_at(2.0, 6.0));
        }, (Mode::Normal, None, Some((4.0, 6.0)))),
        ("v over a set of objects stops visual mode", |s| {
            let clips = SelectionSet { family: selection::SelectionFamily::Objects, grow: None, members: vec![clip_member(3)], ..ranges("arrange") };
            s.change_selections(|sets| sets.open(SelectionPlace::Window(1), clips));
            s.set_mode(Mode::Visual);
            s.visual_start(Time, &arrange_at(2.0, 4.0));
        }, (Mode::Normal, None, None)),
    ];
    for (what, keys, want) in rows {
        let mut states = ViewStates::default();
        keys(&mut states);
        assert_eq!(visual_left(&states), want, "{what}");
    }
}

#[test]
fn a_listener_of_every_event_hears_the_events_of_a_key_but_not_the_moves_of_the_views() {
    let rows: [(&[&str], &str, bool, bool); 5] = [
        (&[], "undo", false, false),
        (&["undo"], "undo", true, true),
        (&["redo"], "undo", false, false),
        (&["*"], "undo", false, true),
        (&["cursor.*"], "cursor.moved", true, true),
    ];
    for (patterns, name, listens, or_every) in rows {
        let mut states = ViewStates::default();
        for pattern in patterns {
            states.listen(pattern, true);
        }
        assert_eq!((states.listens(name), states.listens_or_every(name)), (listens, or_every), "{name} with listeners of {patterns:?}");
    }
}

#[test]
fn the_rows_of_the_windows_of_the_mixer_are_bounded() {
    let mut states = ViewStates::default();
    let max = WindowId::try_from(MIXER_ROWS_MAX).expect("a small bound");
    assert!((0..max).all(|window| states.set_mixer_row(window, "pan".to_owned())), "windows under the bound keep a row");
    assert!(!states.set_mixer_row(max, "pan".to_owned()), "a new window over the bound keeps none");
    assert!(states.set_mixer_row(0, "mute".to_owned()), "a window that has a row can change it");
    assert!(states.copy_mixer_row(0, 1), "a copy into a window that has a row");
    assert!(!states.copy_mixer_row(0, max), "a copy into a new window over the bound");
    states.forget_mixer_row(3);
    assert!(states.set_mixer_row(max, "pan".to_owned()), "a window that closed makes room");
}
