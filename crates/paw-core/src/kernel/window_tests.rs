//! A window or a seat that closes takes with it each state that the
//! kernel keeps of it: a later read gives what a window or a seat that
//! never had state gives.

use mlua::Lua;

use super::Kernel;
use super::turn_tests::scratch_opts;
use crate::api;

const WINDOW: &str = r##"{ "window": 7, "buffer": { "x": 0, "y": 0, "w": 40, "h": 10 },
    "clip": { "x": 0, "y": 0, "w": 40, "h": 10 }, "column": 0, "heads": 10, "timeline_x": 10,
    "timeline_width": 30, "rows": [], "master_colour": "#808080" }"##;

/// A store of the kernel: how Lua gives window 7 a state, and how Lua
/// reads the state of a window `w` as a text.
struct Store {
    what: &'static str,
    give: &'static str,
    read: &'static str,
}

const STORES: [Store; 3] = [
    Store { what: "the row of the mixer", give: "api.mixer_row_set(7, 'pan')", read: "return api.mixer_row(w)" },
    Store {
        what: "the state of the piano roll",
        give: "local s = api.roll_window(7); s.tick = 960; api.roll_window_set(7, s)",
        read: "return tostring(api.roll_window(w).tick)",
    },
    Store {
        what: "the scroll of a view",
        give: "api.view_scroll_set(7, api.view_scroll_id('t', 0, 0), 12, 3)",
        read: "return tostring((api.view_scroll(w, api.view_scroll_id('t', 0, 0))))",
    },
];

fn read(lua: &Lua, store: &Store, window: u64) -> String {
    let chunk = format!("local api = require('paw.api'); local w = {window}; {}", store.read);
    lua.load(chunk).eval().unwrap()
}

#[test]
fn a_window_that_closed_reads_as_a_window_that_never_had_state() {
    let home = tempfile::tempdir().unwrap();
    let kernel = Kernel::new(scratch_opts(&home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    for store in &STORES {
        lua.load(format!("local api = require('paw.api'); {}", store.give)).exec().unwrap();
        assert_ne!(read(&lua, store, 7), read(&lua, store, 8), "{}: window 7 has a state", store.what);
    }
    let kept_paint = || kernel.shared.screen.kept_paint.borrow().keys().copied().collect::<Vec<_>>();
    kernel.shared.screen.kept_paint.borrow_mut().insert(7, serde_json::from_str(WINDOW).unwrap());
    lua.load("require('paw.api').window_closed(7)").exec().unwrap();
    assert!(kept_paint().is_empty(), "the paint kept for a move of the cursor: window 7 closed");
    for store in &STORES {
        assert_eq!(read(&lua, store, 7), read(&lua, store, 8), "{}: window 7 closed", store.what);
    }
}

#[test]
fn a_seat_that_closed_has_no_prompt_and_no_view_state() {
    let home = tempfile::tempdir().unwrap();
    let kernel = Kernel::new(scratch_opts(&home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    let state = "local api = require('paw.api'); api.ui_seat(5); local open = api.cmdline_state() ~= nil; \
                 local row = api.mixer_row(7); api.ui_seat(0); return open, row";
    lua.load("local api = require('paw.api'); api.ui_seat(5); api.cmdline_open({prompt = ':'}); api.mixer_row_set(7, 'pan'); api.ui_seat(0)").exec().unwrap();
    let open: (bool, String) = lua.load(state).eval().unwrap();
    assert_eq!(open, (true, "pan".to_owned()), "seat 5 has a prompt and a row of the mixer");
    lua.load("require('paw.api').seat_closed(5)").exec().unwrap();
    let closed: (bool, String) = lua.load(state).eval().unwrap();
    assert_eq!(closed, (false, "volume".to_owned()), "seat 5 closed");
}
