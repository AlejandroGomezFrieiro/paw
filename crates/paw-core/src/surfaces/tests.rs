//! The store of surfaces: the cache of the cells, the view state of each
//! window, and the windows of the last whole frame of each seat.

use paw_scene::cells::Color;
use paw_scene::surface::{Motion, Only, Surface, SurfaceBox};

use super::{Acted, Held, Shown, SurfaceKey, SurfaceMouse, Surfaces};
use crate::grid::{Rect, Style};

const VIEW: &str = "cards";
const AREA: Rect = Rect { x: 0, y: 0, w: 10, h: 4 };

fn key(seat: u64, window: u64) -> SurfaceKey {
    SurfaceKey { seat, window }
}

fn card(id: u64, y: f32) -> SurfaceBox {
    SurfaceBox { id, kind: "card".into(), rect: [0.0, y, 4.0, 1.0], beat: None, row: None, more: Vec::new(), info: None }
}

/// A page of `rows` rows of one cell, 10 cells wide, with a box of each
/// id of `ids` on its own row, from the top.
fn page(rows: f32, ids: &[u64]) -> Surface {
    let boxes = ids.iter().zip(0_u16..).map(|(&id, row)| card(id, f32::from(row))).collect();
    Surface { size: [10.0, rows], boxes, ..Surface::default() }
}

/// A store with the window `key` of [`VIEW`] made from `surface`, and
/// drawn once in [`AREA`].
fn shown(key: SurfaceKey, surface: Surface) -> Surfaces {
    let mut surfaces = Surfaces::default();
    surfaces.made(key, VIEW, (AREA.w, AREA.h), Ok(surface));
    surfaces.draw(key, VIEW, AREA, Style::default());
    surfaces
}

fn window(area: Rect, surface: Option<u64>) -> Shown {
    Shown { area, view: VIEW.into(), background: None, surface, focused: false, overlay: false, mouse: SurfaceMouse::Kernel }
}

fn ground(index: u8) -> Style {
    Style { bg: Some(Color::Indexed(index)), ..Style::default() }
}

#[test]
fn the_cells_of_a_window_follow_a_new_style_of_the_ground() {
    let mut surfaces = shown(key(0, 1), page(4.0, &[1]));
    let bg = |surfaces: &mut Surfaces, style: Style| {
        let drawn = surfaces.draw(key(0, 1), VIEW, AREA, style);
        drawn.cells.expect("a good surface has cells").cells.last().map(|cell| cell.bg)
    };
    assert_eq!(bg(&mut surfaces, ground(1)), Some(Color::Indexed(1)), "the first ground");
    assert_eq!(bg(&mut surfaces, ground(2)), Some(Color::Indexed(2)), "a new theme gives a new ground");
}

#[test]
fn a_window_is_uncovered_until_a_later_window_takes_one_of_its_cells() {
    let surface = Rect { x: 0, y: 0, w: 10, h: 4 };
    let rows = [
        (Rect { x: 10, y: 0, w: 5, h: 4 }, true, "a window beside it"),
        (Rect { x: 9, y: 3, w: 5, h: 4 }, false, "a window over its last cell"),
    ];
    for (later, uncovered, what) in rows {
        let mut surfaces = Surfaces::default();
        surfaces.frame_start(0);
        surfaces.composed(0, window(surface, Some(1)));
        surfaces.composed(0, window(later, None));
        assert_eq!(surfaces.uncovered(0, 1).is_some(), uncovered, "{what}");
    }
}

#[test]
fn a_seat_that_closes_takes_only_its_own_windows() {
    let mut surfaces = shown(key(0, 1), page(4.0, &[1]));
    surfaces.made(key(1, 1), VIEW, (AREA.w, AREA.h), Ok(page(4.0, &[1])));
    surfaces.set_cursor(key(0, 1), 1);
    surfaces.set_cursor(key(1, 1), 1);
    surfaces.close_seat(1);
    assert_eq!(surfaces.take_moved(1), [], "the moves of the seat that closed");
    assert_eq!(surfaces.take_moved(0), [key(0, 1)], "the moves of the other seat");
    assert_eq!((surfaces.cursor(key(0, 1)), surfaces.cursor(key(1, 1))), (Some(1), None), "the cursors");
}

#[test]
fn a_window_that_closes_takes_its_surface_and_its_view_state() {
    let mut surfaces = shown(key(0, 1), page(4.0, &[1, 2]));
    surfaces.set_cursor(key(0, 1), 2);
    surfaces.close_window(0, 1);
    assert_eq!((surfaces.cursor(key(0, 1)), surfaces.take_moved(0)), (None, vec![]), "no cursor and no move");
}

#[test]
fn a_cursor_whose_box_goes_moves_to_the_nearest_stop() {
    let mut surfaces = shown(key(0, 1), page(4.0, &[1, 2, 3]));
    surfaces.set_cursor(key(0, 1), 3);
    surfaces.made(key(0, 1), VIEW, (AREA.w, AREA.h), Ok(page(4.0, &[1, 7, 8])));
    assert_eq!(surfaces.cursor(key(0, 1)), Some(8), "the box on the row of the old box");
}

#[test]
fn a_selection_keeps_only_stops_and_a_clear_takes_it() {
    let mut surfaces = shown(key(0, 1), page(4.0, &[1, 2]));
    assert_eq!(surfaces.clear(key(0, 1)), Acted::Still, "nothing to clear");
    surfaces.select(key(0, 1), &[2, 9]);
    assert_eq!(surfaces.windows[&key(0, 1)].selected, [2], "an id with no box is not selected");
    assert_eq!(surfaces.clear(key(0, 1)), Acted::Moved, "the clear");
    assert!(surfaces.windows[&key(0, 1)].selected.is_empty(), "no selection after it");
}

#[test]
fn a_scroll_stays_in_the_bounds_of_the_surface() {
    let mut surfaces = shown(key(0, 1), page(10.0, &[1]));
    let rows = [([0.0, -1.0], Acted::Still, 0.0), ([0.0, 4.0], Acted::Moved, 4.0), ([0.0, 9.0], Acted::Moved, 6.0)];
    for (by, acted, top) in rows {
        assert_eq!(surfaces.scroll_by(key(0, 1), by), acted, "by {by:?}");
        let got = surfaces.windows[&key(0, 1)].scroll[1];
        assert!((got - top).abs() < 1e-9, "the top after {by:?}: got {got}, want {top}");
    }
    let page = surfaces.page(key(0, 1));
    assert!((page - 4.0).abs() < 1e-9, "a page is the height of the window: got {page}");
}

#[test]
fn a_pushed_surface_wins_over_the_maker() {
    let mut surfaces = Surfaces::default();
    let size = (AREA.w, AREA.h);
    assert!(surfaces.needs_make(key(0, 1), VIEW, size), "a new window");
    surfaces.made(key(0, 1), VIEW, size, Ok(page(4.0, &[1])));
    assert!(!surfaces.needs_make(key(0, 1), VIEW, size), "the same size");
    surfaces.changed(VIEW);
    assert!(surfaces.needs_make(key(0, 1), VIEW, size), "after a change");
    surfaces.push(VIEW, Ok(page(4.0, &[5]))).expect("a good surface");
    assert!(!surfaces.needs_make(key(0, 1), VIEW, size), "a pushed surface");
    let moved = surfaces.run_motion(key(0, 1), Motion::Last, None, Only::default());
    assert_eq!((moved, surfaces.cursor(key(0, 1))), (Acted::Still, Some(5)), "the window shows the pushed surface");
}

#[test]
fn a_change_that_the_maker_asks_while_it_runs_asks_one_more_call() {
    let mut surfaces = Surfaces::default();
    let size = (AREA.w, AREA.h);
    surfaces.making(key(0, 1), VIEW);
    surfaces.changed(VIEW);
    surfaces.made(key(0, 1), VIEW, size, Ok(page(4.0, &[1])));
    assert!(surfaces.needs_make(key(0, 1), VIEW, size), "the change inside the maker");
}

#[test]
fn a_seat_that_closes_takes_its_pointer_and_leaves_the_pointer_of_the_others() {
    let mut surfaces = shown(key(1, 1), page(4.0, &[1]));
    surfaces.made(key(0, 1), VIEW, (AREA.w, AREA.h), Ok(page(4.0, &[1])));
    for seat in [0, 1] {
        surfaces.hold(seat, Some(Held::Lua));
        surfaces.hover(seat, Some((key(seat, 1), 1)));
    }
    surfaces.close_seat(1);
    assert_eq!((surfaces.held(1), surfaces.pointers.hovered.get(&1)), (None, None), "the seat that closed");
    assert_eq!((surfaces.held(0), surfaces.pointers.hovered.get(&0)), (Some(Held::Lua), Some(&key(0, 1))), "the other seat");
}

#[test]
fn an_animation_calls_each_seat_that_shows_a_window_of_it() {
    type Row = (&'static str, [Vec<Shown>; 2], Vec<SurfaceKey>);
    let rows: [Row; 4] = [
        ("a window in the first seat only", [vec![window(AREA, Some(1))], vec![]], vec![key(0, 1)]),
        ("a window in the second seat only", [vec![window(AREA, None)], vec![window(AREA, Some(2))]], vec![key(1, 2)]),
        ("a window in each seat", [vec![window(AREA, Some(1))], vec![window(AREA, Some(2))]], vec![key(0, 1), key(1, 2)]),
        ("a window that each seat hides", [vec![window(AREA, Some(1)), window(AREA, None)], vec![window(AREA, Some(2)), window(AREA, None)]], vec![]),
    ];
    for (what, seats, want) in rows {
        let mut surfaces = Surfaces::default();
        surfaces.animate(VIEW, 60.0);
        for (seat, list) in (0..).zip(seats) {
            surfaces.frame_start(seat);
            for shown in list {
                surfaces.composed(seat, shown);
            }
        }
        let due: Vec<SurfaceKey> = surfaces.due_animations(0.0).into_iter().map(|(key, ..)| key).collect();
        assert_eq!(due, want, "{what}");
        assert_eq!(surfaces.animating(), !want.is_empty(), "the ticker agrees: {what}");
    }
}
