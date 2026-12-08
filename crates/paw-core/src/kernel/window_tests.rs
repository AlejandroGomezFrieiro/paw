//! The paint that the painter keeps of a window of the arrange view, for
//! a move of the cursor alone, goes with the window.

use mlua::Lua;

use super::Kernel;
use super::turn_tests::scratch_opts;
use crate::api;

const WINDOW: &str = r##"{ "window": 7, "buffer": { "x": 0, "y": 0, "w": 40, "h": 10 },
    "clip": { "x": 0, "y": 0, "w": 40, "h": 10 }, "column": 0, "heads": 10, "timeline_x": 10,
    "timeline_width": 30, "rows": [], "master_colour": "#808080" }"##;

const NOT_PAINTED: &str = "the last whole frame did not paint the window";

#[test]
fn a_window_that_closed_has_no_paint_for_a_move_of_the_cursor() {
    let home = tempfile::tempdir().unwrap();
    let kernel = Kernel::new(scratch_opts(&home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    let moved = "return require('paw.api').arrange_moved(7, {}).declined";
    let keep = || kernel.shared.screen.kept_paint.borrow_mut().insert(7, serde_json::from_str(WINDOW).unwrap());
    keep();
    let kept: Option<String> = lua.load(moved).eval().unwrap();
    assert_ne!(kept.as_deref(), Some(NOT_PAINTED), "the kept paint of the window draws the move");
    keep();
    lua.load("require('paw.api').row_map_forget(7)").exec().unwrap();
    let gone: Option<String> = lua.load(moved).eval().unwrap();
    assert_eq!(gone.as_deref(), Some(NOT_PAINTED), "the window closed");
}
