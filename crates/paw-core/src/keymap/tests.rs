use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::clipfile::TPQ;
use crate::model::{Clip, Id, Part, Project};
use crate::rows::{Row, RowKind, RowMap};
use crate::view_state::{Cursor, GrowShape, SeatId, SelectionFamily, SelectionGrow, SelectionSet};

const SEAT: SeatId = 0;

fn keys(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

fn binding(id: BindingId, written: &str, command: Option<&str>) -> Binding {
    Binding { id, keys: keys(written), command: command.map(str::to_owned), ..Binding::default() }
}

fn of_grammar(id: BindingId, written: &str, command: Option<&str>, grammar: Grammar) -> Binding {
    Binding { grammar, linewise: true, ..binding(id, written, command) }
}

/// A binding of a test: its scope, its origin, its keys as written with a
/// space between keys, and its id.
type Put<'a> = (&'a str, Origin, &'a str, BindingId);

/// Puts each binding in normal mode.
fn keymap(bindings: &[Put]) -> Keymap {
    let mut map = Keymap::default();
    for &(scope, origin, written, id) in bindings {
        map.bindings.put(Mode::Normal, scope, origin, binding(id, written, None));
    }
    map
}

/// The binding that the lookup found, and whether a longer binding waits.
type Looked = (Option<BindingId>, bool);

fn found(map: &Keymap, scopes: &[&str], typed: &str) -> Looked {
    let found = map.bindings.lookup(Mode::Normal, scopes, typed);
    (found.exact.map(|binding| binding.id), found.longer)
}

#[test]
fn a_key_finds_the_binding_of_the_order_of_lookup() {
    use Origin::{Default as D, Extension as E, User as U};
    let cases: &[(&str, &[Put], Looked)] = &[
        ("the user wins over an extension that came later", &[("global", U, "x", 1), ("global", E, "x", 2)], (Some(1), false)),
        ("an extension wins over a default that came later", &[("global", E, "x", 1), ("global", D, "x", 2)], (Some(1), false)),
        ("in one origin the last binding wins", &[("global", D, "x", 1), ("global", D, "x", 2)], (Some(2), false)),
        ("a default of the view wins over a user key of the global scope", &[("global", U, "x", 1), ("arrange", D, "x", 2)], (Some(2), false)),
        ("a longer binding in another scope makes the key wait", &[("arrange", D, "x", 1), ("global", D, "x y", 2)], (Some(1), true)),
        ("a binding of a scope that is not open is not found", &[("mixer", U, "x", 1)], (None, false)),
    ];
    for (name, bindings, want) in cases {
        assert_eq!(found(&keymap(bindings), &["arrange", "global"], "x"), *want, "{name}");
    }
}

#[test]
fn a_binding_that_goes_leaves_the_one_of_a_lower_origin() {
    let mut map = keymap(&[("global", Origin::Default, "x", 1), ("global", Origin::User, "x", 2)]);
    map.bindings.remove(Mode::Normal, "global", Origin::User, &keys("x"));
    assert_eq!(found(&map, &["global"], "x"), (Some(1), false));
    map.bindings.remove(Mode::Normal, "global", Origin::Default, &keys("x"));
    assert_eq!(found(&map, &["global"], "x"), (None, false));
}

#[test]
fn a_new_leader_moves_each_binding_on_it() {
    let mut map = keymap(&[("global", Origin::Default, "<leader> m", 1)]);
    assert_eq!(found(&map, &["global"], "<Space>m"), (Some(1), false));
    assert_eq!(found(&map, &["global"], "<Space>"), (None, true));
    map.bindings.set_leaders(keys(","), keys("\\"));
    assert_eq!(found(&map, &["global"], ",m"), (Some(1), false));
    assert_eq!(found(&map, &["global"], "<Space>"), (None, false));
}

fn native() -> Native {
    Native { scopes: vec!["global".into()], hint_delay: 500.0, wait_draws_all: false, view: "arrange".into(), window: 1, ..Native::default() }
}

/// A row map whose rows and scope are the parts `parts`.
fn row_map(parts: &[Id], master: Option<Id>) -> RowMap {
    let rows = parts.iter().map(|&part| Row { part, kind: RowKind::Part }).collect();
    RowMap { rows, parts: parts.to_vec(), scope_parts: parts.to_vec(), master, ..RowMap::default() }
}

fn over(map: &RowMap) -> Over<'_> {
    Over { map, lanes: true, stops: true, master: map.master }
}

/// A keymap with `j` and `gg` on built-in actions, `x` on a command of Lua,
/// `d` on the built-in delete, `gx` on an operator of Lua, `iw` on a text
/// object of Lua, and the kernel free to take the keys of the seat.
fn fed_keymap() -> Keymap {
    let mut map = Keymap::default();
    for (id, written, command) in [(1, "j", Some("cursor.down")), (2, "g g", Some("cursor.first_part")), (3, "x", None)] {
        map.bindings.put(Mode::Normal, "global", Origin::Default, binding(id, written, command));
    }
    map.bindings.put(Mode::Normal, "global", Origin::Default, of_grammar(4, "d", Some("operator.delete"), Grammar::Operator));
    map.bindings.put(Mode::Normal, "global", Origin::Default, of_grammar(5, "g x", None, Grammar::Operator));
    for (id, written, command) in [(1, "j", Some("cursor.down")), (2, "g g", Some("cursor.first_part"))] {
        map.bindings.put(Mode::Operator, "global", Origin::Default, of_grammar(id, written, command, Grammar::Motion));
    }
    map.bindings.put(Mode::Operator, "global", Origin::Default, of_grammar(6, "i w", None, Grammar::Object));
    map.bindings.put(Mode::Operator, "global", Origin::Default, of_grammar(10, "i c", Some("object.clip"), Grammar::Object));
    map.bindings.put(Mode::Normal, "global", Origin::Default, binding(11, "p", Some("edit.paste")));
    for (id, written, command) in [(7, "q", "macro.record"), (8, "@", "macro.play"), (9, ".", "change.repeat")] {
        map.bindings.put(Mode::Normal, "global", Origin::Default, binding(id, written, Some(command)));
    }
    map.seats.set_native(SEAT, Some(native()));
    map
}

/// What the kernel did with each key in normal mode, in short: `run
/// <action> <count>`, `wait`, `drop`, `lua`.
fn feed_all(map: &mut Keymap, typed: &[&str]) -> Vec<String> {
    feed_in(map, Mode::Normal, typed)
}

/// What the kernel did with each key in `mode`, as [`feed_all`] gives it.
fn feed_in(map: &mut Keymap, mode: Mode, typed: &[&str]) -> Vec<String> {
    typed
        .iter()
        .map(|key| match map.feed(SEAT, Typed { key, now: 0.0, mode }, None) {
            Fed::Runs { action, .. } => {
                let typed = map.seats.ran(SEAT);
                format!("run {action:?} {:?} after {:?}", typed.count, typed.keys)
            }
            Fed::Waits { .. } => "wait".into(),
            Fed::Dropped { .. } => "drop".into(),
            Fed::Escapes => "escape".into(),
            Fed::Lua => "lua".into(),
            Fed::Operates { operator, target } => {
                let typed = map.seats.ran(SEAT);
                let target = match target {
                    Target::Rows => "rows".to_owned(),
                    Target::Motion(action, _) => format!("{action:?}"),
                    Target::Object(object, _) => format!("{object:?}"),
                    Target::Lua(binding) => format!("lua {}", binding.id),
                    Target::Visual => "visual".to_owned(),
                };
                format!("operator {} on {target} {:?} after {:?}", operator.id, typed.times(), typed.keys_typed(key))
            }
            Fed::Register { command, name, .. } => {
                let typed = map.seats.ran(SEAT);
                format!("{command:?} {name:?} {:?}", typed.count)
            }
            Fed::Edits { edit, .. } => {
                let typed = map.seats.ran(SEAT);
                format!("edit {edit:?} {:?} after {:?}", typed.count, typed.keys_typed(key))
            }
        })
        .collect()
}

/// The keys, the count and the time of the hint that wait for Lua.
type Left = Option<(Vec<String>, Option<u32>, Option<f64>)>;

/// A case of the keys of a seat: its name, the keys typed, what the kernel
/// did with each key, and the keys that wait for Lua at the end.
type Case<'a> = (&'a str, &'a [&'a str], &'a [&'a str], Left);

fn left(map: &mut Keymap) -> Left {
    map.seats.take_typing(SEAT).map(|typing| (typing.keys, typing.count, typing.hint_at))
}

#[test]
fn a_key_goes_to_the_kernel_or_to_lua_by_the_keys_that_wait() {
    let cases: [Case; 12] = [
        ("a motion runs", &["j"], &["run Down None after []"], None),
        ("a count goes with the action", &["1", "2", "j"], &["wait", "wait", "run Down Some(12) after []"], None),
        ("a first 0 is a key, not a count", &["0"], &["lua"], None),
        ("a key that waits, then the action", &["g", "g"], &["wait", "run FirstPart None after [\"g\"]"], None),
        ("Esc drops what waits", &["3", "g", "<Esc>"], &["wait", "wait", "drop"], None),
        ("Esc with nothing typed is for Lua", &["<Esc>"], &["lua"], None),
        (
            "a key of Lua leaves the count for Lua",
            &["2", "x"],
            &["wait", "lua"],
            Some((vec![], Some(2), Some(500.0))),
        ),
        ("an edit runs with its count", &["2", "p"], &["wait", "edit Paste Some(2) after [\"2\", \"p\"]"], None),
        ("a built-in text object gives the region", &["d", "i", "c"], &["wait", "wait", "operator 4 on Clip None after [\"d\", \"i\", \"c\"]"], None),
        ("a register name that is not one waits for nothing", &["\"", "!"], &["wait", "drop"], None),
        ("an Alt key in place of the name of a macro is for Lua", &["q", "<A-:>"], &["wait", "lua"], Some((keys("q"), None, Some(500.0)))),
        (
            "a key with no binding after a wait leaves the keys for Lua",
            &["g", "q"],
            &["wait", "lua"],
            Some((keys("g"), None, Some(500.0))),
        ),
    ];
    for (name, typed, want, left_want) in cases {
        let mut map = fed_keymap();
        assert_eq!(feed_all(&mut map, typed), want, "{name}");
        assert_eq!(left(&mut map), left_want, "{name}: what Lua goes on from");
    }
}

/// The keymap of [`fed_keymap`] with the keys of visual mode: `j` and `v`
/// on built-in actions, `d` on the built-in delete, `iw` on a text object
/// of Lua, and `<Esc>` in the scope `hint` that a suggestion opens.
fn visual_keymap() -> Keymap {
    let mut map = fed_keymap();
    map.bindings.put(Mode::Visual, "global", Origin::Default, of_grammar(1, "j", Some("cursor.down"), Grammar::Motion));
    map.bindings.put(Mode::Visual, "global", Origin::Default, binding(10, "v", Some("visual")));
    map.bindings.put(Mode::Visual, "global", Origin::Default, of_grammar(4, "d", Some("operator.delete"), Grammar::Operator));
    map.bindings.put(Mode::Visual, "global", Origin::Default, of_grammar(12, "y", Some("operator.yank"), Grammar::Operator));
    map.bindings.put(Mode::Visual, "global", Origin::Default, of_grammar(13, "c", Some("operator.change"), Grammar::Operator));
    map.bindings.put(Mode::Visual, "global", Origin::Default, of_grammar(14, "g x", None, Grammar::Operator));
    map.bindings.put(Mode::Visual, "global", Origin::Default, of_grammar(6, "i w", None, Grammar::Object));
    map.bindings.put(Mode::Visual, "hint", Origin::Default, binding(11, "<Esc>", None));
    map
}

#[test]
fn each_key_in_visual_mode_goes_where_its_binding_says() {
    let cases: [(&str, &[&str], &[&str]); 11] = [
        ("a motion runs with its count", &["2", "j"], &["wait", "run Down Some(2) after []"]),
        ("v runs", &["v"], &["run Visual { shape: Time } None after []"]),
        ("Esc stops visual mode", &["<Esc>"], &["escape"]),
        ("Esc after a count drops the count", &["2", "<Esc>"], &["wait", "drop"]),
        ("d acts on the range in the kernel", &["d"], &["operator 4 on visual None after [\"d\"]"]),
        ("y acts on the range in the kernel", &["y"], &["operator 12 on visual None after [\"y\"]"]),
        ("a count and a register go with the operator", &["\"", "a", "2", "d"], &["wait", "wait", "wait", "operator 4 on visual Some(2) after [\"\\\"\", \"a\", \"2\", \"d\"]"]),
        ("c opens insert mode in Lua", &["c"], &["lua"]),
        ("an operator of Lua acts on the selection in Lua", &["g", "x"], &["wait", "lua"]),
        ("a text object is for Lua", &["i", "w"], &["wait", "lua"]),
        ("a key of normal mode is not one of visual mode", &["q"], &["lua"]),
    ];
    for (name, typed, want) in cases {
        let mut map = visual_keymap();
        assert_eq!(feed_in(&mut map, Mode::Visual, typed), want, "{name}");
    }
}

#[test]
fn esc_in_visual_mode_goes_to_lua_when_a_scope_inside_the_view_maps_it() {
    let mut map = visual_keymap();
    let shape = Native { scopes: vec!["hint".into(), "arrange".into(), "global".into()], ..native() };
    map.seats.set_native(SEAT, Some(shape));
    assert_eq!(feed_in(&mut map, Mode::Visual, &["<Esc>"]), ["lua"]);
}

#[test]
fn only_a_scope_inside_the_view_holds_a_key() {
    let mut map = Keymap::default();
    for (mode, scope, id) in [
        (Mode::Visual, "hint", 1),
        (Mode::Visual, "arrange", 2),
        (Mode::Visual, "global", 3),
        (Mode::Insert, "suggest", 4),
        (Mode::Visual, "arrange.lane", 5),
    ] {
        map.bindings.put(mode, scope, Origin::Default, binding(id, "<Esc>", None));
    }
    map.bindings.put(Mode::Visual, "arrange", Origin::Default, binding(6, "q", None));
    let cases: &[(&str, Mode, &[&str], &str, bool)] = &[
        ("the view and global map it, no inner scope", Mode::Visual, &["arrange", "global"], "<Esc>", false),
        ("a hint scope over the arrange view maps it", Mode::Visual, &["hint", "arrange", "global"], "<Esc>", true),
        ("a hint scope that does not map the key", Mode::Visual, &["hint", "arrange", "global"], "q", false),
        ("a part scope that maps it", Mode::Visual, &["arrange.lane", "arrange", "global"], "<Esc>", true),
        ("a part scope that does not map it", Mode::Visual, &["arrange.clip", "arrange", "global"], "<Esc>", false),
        ("an insert scope maps it in insert mode", Mode::Insert, &["suggest", "arrange", "global"], "<Esc>", true),
        ("an insert scope in another mode", Mode::Normal, &["suggest", "arrange", "global"], "<Esc>", false),
        ("a view with no focus: only global", Mode::Visual, &["global"], "<Esc>", false),
        ("no scopes", Mode::Visual, &[], "<Esc>", false),
    ];
    for (name, mode, scopes, key, want) in cases {
        assert_eq!(map.bindings.held(*mode, scopes, key), *want, "{name}");
    }
}

#[test]
fn with_no_shape_from_lua_each_key_is_for_lua() {
    let mut map = fed_keymap();
    map.seats.set_native(SEAT, None);
    assert_eq!(feed_all(&mut map, &["2", "j"]), ["lua", "lua"]);
}

#[test]
fn after_a_key_of_lua_each_key_of_the_turn_is_for_lua() {
    let mut map = fed_keymap();
    assert_eq!(feed_all(&mut map, &["x", "j", "2", "j"]), ["lua", "lua", "lua", "lua"]);
}

fn project(clips: &[(f64, f64)]) -> Project {
    let mut project = Project::default();
    for id in 1..=3 {
        let mut part = Part::new(id);
        if id == 1 {
            part.clips = clips
                .iter()
                .enumerate()
                .map(|(n, &(start, length))| {
                    let clip: Clip = serde_json::from_value(json!({
                        "id": 10 + n, "name": "c", "start": start, "length": length, "muted": false,
                        "content": { "kind": "midi", "notes": [] },
                    }))
                    .expect("a clip");
                    Arc::new(clip)
                })
                .collect::<Vec<_>>()
                .into();
        }
        project.parts.push(Arc::new(part));
    }
    project
}

fn at(part: Id, tick: i64) -> Cursor {
    Cursor { part: Some(part), tick, want: tick, ..Cursor::default() }
}

#[test]
fn each_built_in_action_moves_the_cursor_as_its_command() {
    const T: i64 = TPQ as i64;
    let song = project(&[(4.0, 4.0), (12.0, 2.0)]);
    let master = song.master.id();
    let rows = row_map(&[1, 2, 3], Some(master));
    let cases = [
        ("j goes down a row", Action::Down, None, at(1, 0), Some(at(2, 0))),
        ("a count of j stops on the master after the last row", Action::Down, Some(5), at(1, 0), Some(at(master, 0))),
        ("k from the master goes to the last row", Action::Up, None, at(master, 0), Some(at(3, 0))),
        ("k stops at the first row", Action::Up, Some(4), at(2, 0), Some(at(1, 0))),
        ("gg goes to the first part", Action::FirstPart, None, at(3, 0), Some(at(1, 0))),
        ("2G goes to part 2", Action::LastPart, Some(2), at(1, 0), Some(at(2, 0))),
        ("G goes to the last part", Action::LastPart, None, at(1, 0), Some(at(3, 0))),
        ("w goes to the start of the next clip", Action::NextClip, None, at(1, 0), Some(at(1, 4 * T))),
        ("w after the last start goes to the end of the last clip", Action::NextClip, None, at(1, 12 * T), Some(at(1, 14 * T))),
        ("b goes back over the starts of clips to the start of the song", Action::PrevClip, Some(3), at(1, 13 * T), Some(at(1, 0))),
    ];
    let scoped = RowMap { scope: Some((2.0, 13.0)), ..rows.clone() };
    let asked = |part, tick, want| Some(Cursor { want, ..at(part, tick) });
    let in_scope = [
        ("w in a scope stops at its end", Action::NextClip, None, at(1, 12 * T), asked(1, 13 * T, 14 * T)),
        ("b in a scope stops at its start", Action::PrevClip, Some(3), at(1, 13 * T), asked(1, 2 * T, 0)),
        ("j from the edge that w asked past stays at the edge", Action::Down, None, Cursor { want: 14 * T, ..at(1, 13 * T) }, asked(2, 13 * T, 14 * T)),
        ("k from the edge that w asked past stays at the edge", Action::Up, None, Cursor { want: 14 * T, ..at(2, 13 * T) }, asked(1, 13 * T, 14 * T)),
    ];
    for (name, action, count, from, want) in cases {
        let moved = action.run(count, from, over(&rows), &song).map(|moved| moved.cursor);
        assert_eq!(moved, want, "{name}");
    }
    for (name, action, count, from, want) in in_scope {
        let moved = action.run(count, from, over(&scoped), &song).map(|moved| moved.cursor);
        assert_eq!(moved, want, "{name}");
    }
}

#[test]
fn the_kernel_runs_a_command_line_only_when_it_has_its_action() {
    let rows = [
        ("a motion", "cursor.down", Some(Action::Down)),
        ("zi", "zoom by=2", Some(Action::Zoom { by: 2.0 })),
        ("zo", "zoom by=0.5", Some(Action::Zoom { by: 0.5 })),
        ("zh", "scroll by=-1", Some(Action::Scroll { bars: -1.0 })),
        ("a zoom to a number of columns is for Lua", "zoom 4", None),
        ("a zoom that fits the song is for Lua", "zoom fit", None),
        ("a zoom by nothing is for Lua", "zoom by=0", None),
        ("a scroll with no bars is for Lua", "scroll", None),
        ("a motion with an argument is for Lua", "cursor.down by=2", None),
        ("another command", "write", None),
    ];
    for (what, line, want) in rows {
        assert_eq!(Action::named(line), want, "{what}: {line}");
    }
}

#[test]
fn a_move_by_rows_goes_back_to_the_tick_that_the_last_move_of_time_asked_for() {
    let rows = row_map(&[1, 2], None);
    let from = Cursor { tick: 0, want: 960, ..at(1, 0) };
    let moved = Action::Down.run(None, from, over(&rows), &project(&[])).map(|moved| moved.cursor);
    assert_eq!(moved, Some(Cursor { tick: 960, want: 960, ..at(2, 0) }));
    assert_eq!(Action::Down.run(None, at(3, 0), over(&rows), &project(&[])), None, "a part off the rows is for Lua");
}

#[test]
fn an_operator_waits_in_the_kernel_for_its_region() {
    let cases: [Case; 7] = [
        ("the key again gives whole rows", &["d", "d"], &["wait", "operator 4 on rows None after [\"d\", \"d\"]"], None),
        (
            "a register goes first in the keys of the command",
            &["2", "\"", "a", "d", "d"],
            &["wait", "wait", "wait", "wait", "operator 4 on rows Some(2) after [\"\\\"\", \"a\", \"2\", \"d\", \"d\"]"],
            None,
        ),
        (
            "the counts before and after multiply",
            &["2", "d", "3", "j"],
            &["wait", "wait", "wait", "operator 4 on Down Some(6) after [\"2\", \"d\", \"3\", \"j\"]"],
            None,
        ),
        ("a motion of more keys waits", &["d", "g", "g"], &["wait", "wait", "operator 4 on FirstPart None after [\"d\", \"g\", \"g\"]"], None),
        ("a text object of Lua", &["d", "i", "w"], &["wait", "wait", "operator 4 on lua 6 None after [\"d\", \"i\", \"w\"]"], None),
        ("an operator of Lua", &["g", "x", "j"], &["wait", "wait", "operator 5 on Down None after [\"g\", \"x\", \"j\"]"], None),
        ("Esc drops the operator", &["d", "<Esc>"], &["wait", "drop"], None),
    ];
    for (name, typed, want, left_want) in cases {
        let mut map = fed_keymap();
        assert_eq!(feed_all(&mut map, typed), want, "{name}");
        assert_eq!(left(&mut map), left_want, "{name}: what Lua goes on from");
    }
}

#[test]
fn lua_goes_on_from_the_operator_that_waits() {
    let mut map = fed_keymap();
    assert_eq!(feed_all(&mut map, &["2", "d", "x"]), ["wait", "wait", "lua"]);
    let typing = map.seats.take_typing(SEAT).expect("the operator waits for Lua");
    let waiting = typing.operator.expect("an operator");
    assert_eq!((waiting.id, waiting.count, waiting.keys), (4, Some(2), keys("d")));
}

#[test]
fn a_command_of_the_registers_waits_in_the_kernel_for_the_name_of_its_register() {
    let cases: [Case; 5] = [
        ("q waits for the register to record into", &["q", "a"], &["wait", "Record Some(\"a\") None"], None),
        ("@ takes its count and its register", &["3", "@", "a"], &["wait", "wait", "Play Some(\"a\") Some(3)"], None),
        ("@@ names the last macro", &["@", "@"], &["wait", "Play Some(\"@\") None"], None),
        (". runs at once", &["2", "."], &["wait", "Repeat None Some(2)"], None),
        ("Esc drops the q that waits", &["q", "<Esc>"], &["wait", "drop"], None),
    ];
    for (name, typed, want, left_want) in cases {
        let mut map = fed_keymap();
        assert_eq!(feed_all(&mut map, typed), want, "{name}");
        assert_eq!(left(&mut map), left_want, "{name}: what Lua goes on from");
    }
}

#[test]
fn q_ends_the_macro_that_records_with_no_name_after_it() {
    let mut map = fed_keymap();
    map.seats.registers(SEAT).record("a");
    assert_eq!(feed_all(&mut map, &["q"]), ["Record None None"]);
}

#[test]
fn lua_goes_on_from_a_binding_that_waits_for_a_register() {
    let mut map = fed_keymap();
    assert_eq!(feed_all(&mut map, &["\"", "b", "@"]), ["wait", "wait", "wait"]);
    let typing = map.seats.take_typing(SEAT).expect("@ waits for Lua");
    assert_eq!((typing.register, typing.keys), (Some("b".to_owned()), keys("@")));
}

/// A case of a register: its name, the register named, a yank or not, and
/// whether each register holds the value after it.
type Filled<'a> = (&'a str, Option<&'a str>, bool, &'a [(&'a str, bool)]);

#[test]
fn a_register_holds_what_a_command_put_in_it_by_the_rules_of_vim() {
    let parts = json!({ "kind": "parts" });
    let cases: [Filled; 5] = [
        ("a yank fills the unnamed register and 0", None, true, &[("\"", true), ("0", true), ("a", false)]),
        ("a delete leaves 0 as it was", None, false, &[("\"", true), ("0", false)]),
        ("a named yank fills its register and not 0", Some("a"), true, &[("\"", true), ("a", true), ("0", false)]),
        ("a capital fills the register of its small letter", Some("A"), false, &[("a", true), ("A", false)]),
        ("_ discards", Some("_"), true, &[("\"", false), ("_", false)]),
    ];
    for (name, register, yank, holds) in cases {
        let mut registers = Registers::default();
        registers.set(parts.clone(), register, yank);
        for &(which, filled) in holds {
            assert_eq!(registers.all().contains_key(which), filled, "{name}: the register {which}");
        }
    }
}

#[test]
fn a_macro_holds_the_keys_typed_while_it_recorded_and_at_at_plays_the_last_one() {
    let mut registers = Registers::default();
    assert!(!registers.record("1"), "a macro goes in a register named by a letter");
    assert!(registers.record("Q"), "a capital records into its small letter");
    for key in ["j", "<C-a>"] {
        registers.typed(key);
    }
    assert_eq!(registers.stop(), Some("q".to_owned()));
    assert_eq!(registers.get(Some("q")), Some(&json!({ "kind": "keys", "keys": "j<C-a>" })));
    assert_eq!(registers.macro_keys("@"), None, "no macro played yet");
    assert_eq!(registers.macro_keys("q"), Some(("j<C-a>".to_owned(), "q".to_owned())));
    assert_eq!(registers.macro_keys("@"), Some(("j<C-a>".to_owned(), "q".to_owned())), "@@ plays q again");
    registers.record("Q");
    registers.typed("k");
    registers.stop();
    assert_eq!(registers.get(Some("q")), Some(&json!({ "kind": "keys", "keys": "j<C-a>k" })), "qQ adds to the macro");
}

#[test]
fn a_capital_adds_to_the_register_of_its_small_letter() {
    let cases = [
        ("a list goes after the list", json!({ "kind": "parts", "parts": [1] }), json!({ "kind": "parts", "parts": [2] }), json!({ "kind": "parts", "parts": [1, 2] })),
        ("a text goes after the text", json!({ "kind": "keys", "keys": "j" }), json!({ "kind": "keys", "keys": "k" }), json!({ "kind": "keys", "keys": "jk" })),
        ("a value of another kind takes the place", json!({ "kind": "range", "rows": [1] }), json!({ "kind": "parts", "parts": [2] }), json!({ "kind": "parts", "parts": [2] })),
    ];
    for (name, first, added, want) in cases {
        let mut registers = Registers::default();
        registers.set(first, Some("a"), true);
        registers.set(added, Some("A"), true);
        assert_eq!((registers.get(Some("a")), registers.get(None)), (Some(&want), Some(&want)), "{name}");
    }
}

#[test]
fn dot_types_the_keys_of_the_change_with_the_count_given_to_it() {
    let cases: [(&str, &str, Option<u32>, &str); 4] = [
        ("no count keeps the keys", "d d", None, "d d"),
        ("a count goes before the keys", "d d", Some(3), "3 d d"),
        ("a count replaces the count typed first", "1 2 d j", Some(4), "4 d j"),
        ("a count goes after the register", "\" a d d", Some(2), "\" a 2 d d"),
    ];
    for (name, typed, count, want) in cases {
        let mut registers = Registers::default();
        registers.set_change(Change::Keys { keys: keys(typed) });
        assert_eq!(registers.repeat_keys(count), Some(keys(want)), "{name}");
    }
}

#[test]
fn a_change_that_a_run_of_dot_makes_does_not_replace_the_change_it_repeats() {
    let mut registers = Registers::default();
    registers.set_change(Change::Keys { keys: keys("d d") });
    registers.repeating(true);
    registers.set_change(Change::Keys { keys: keys("3 d d") });
    registers.repeating(false);
    assert_eq!(registers.repeat_keys(None), Some(keys("d d")));
}

#[test]
fn the_keys_of_a_text_are_split_as_paw_keymap_parse_splits_them() {
    let cases = [
        ("jj", "j j"),
        ("<C-a>x", "<C-a> x"),
        ("<C-]>", "<C-]>"),
        ("a b", "a <Space> b"),
        ("<lt>", "<lt>"),
        ("<x", "< x"),
        ("é<Esc>", "é <Esc>"),
    ];
    for (text, want) in cases {
        assert_eq!(split_keys(text), keys(want), "{text}");
    }
    assert_eq!(Bindings::default().parse("<leader>x"), keys("<Space> x"), "a leader is the keys of its option");
}

#[test]
fn the_kernel_reads_an_action_over_boxes_only_with_the_arguments_it_takes() {
    use paw_scene::surface::Motion;
    let rows = [
        ("a motion", "box.down", Some(BoxAction::Motion(Motion::Down))),
        ("a motion of a kind", "box.next kind=note", Some(BoxAction::Motion(Motion::Next))),
        ("a walk along links of a kind", "box.follow link=audio", Some(BoxAction::Motion(Motion::Follow))),
        ("a path that ends before a kind", "box.path_end link=audio before=sink", Some(BoxAction::Motion(Motion::PathEnd))),
        ("an end before on a motion that takes none", "box.next before=sink", None),
        ("a link on a motion that takes none", "box.down link=audio", None),
        ("a beat", "box.at beat=4", Some(BoxAction::Motion(Motion::At(4.0)))),
        ("no beat", "box.at", None),
        ("a beat that is no number", "box.at beat=x", None),
        ("a scroll by rows", "surface.scroll by=-1", Some(BoxAction::Scroll { rows: -1.0, columns: 0.0, pages: 0.0 })),
        ("a scroll by pages", "surface.scroll page=0.5", Some(BoxAction::Scroll { rows: 0.0, columns: 0.0, pages: 0.5 })),
        ("a scroll by nothing", "surface.scroll", None),
        ("a scroll by no number", "surface.scroll by=inf", None),
        ("info", "box.info", Some(BoxAction::Info)),
        ("an unknown action", "box.jump", None),
    ];
    for (what, line, want) in rows {
        assert_eq!(BoxAction::named(line), want, "{what}: {line}");
        assert_eq!(Action::named(line), want.map(Action::Box), "{what} as an action: {line}");
    }
}

/// A set of ranges that the range `grow` grows, with no other member.
fn growing(shape: GrowShape, row: f64, col: f64) -> SelectionSet {
    SelectionSet {
        view: Some("arrange".to_owned()),
        family: SelectionFamily::Ranges,
        kind: None,
        members: Vec::new(),
        primary: None,
        grow: Some(SelectionGrow { shape, row, col }),
        made: None,
        row: None,
        col: None,
    }
}

fn region(kind: RegionKind, rows: (u32, u32), beats: (f64, f64)) -> Option<Region> {
    Some(Region { kind, r0: rows.0, r1: rows.1, c0: beats.0, c1: beats.1 })
}

fn tick(beat: i64) -> i64 {
    beat * i64::from(TPQ)
}

/// A row: its name, the set, the cursor, its tick, the cell that Lua read,
/// and the region that the set gives.
type VisualCase = (&'static str, SelectionSet, CursorPlace, i64, Option<TimeCell>, Option<Region>);

#[test]
fn the_range_of_visual_mode_is_the_region_that_lua_gives_an_operator() {
    let quarter = TimeCell { at: 0, to: tick(1) / 4 };
    let far = TimeCell { at: tick(200), to: tick(200) + tick(1) / 4 };
    let moved_back = TimeCell { at: tick(8), to: tick(9) };
    let with = |field: &str, value: serde_json::Value| {
        let mut set = serde_json::to_value(growing(GrowShape::Time, 1.0, 0.0)).expect("a set is JSON");
        set[field] = value;
        serde_json::from_value::<SelectionSet>(set).expect("a set from JSON")
    };
    let made = with("made", json!({ "key": "i c", "count": 1, "row": 1.0, "col": 0.0, "at_row": 1.0, "at_col": 0.0, "finish": 4.0 }));
    let two_members = with("members", json!([{ "region": { "kind": "char", "r0": 1.0, "r1": 1.0, "c0": 0.0, "c1": 4.0 } }]));
    let objects = SelectionSet { family: SelectionFamily::Objects, ..growing(GrowShape::Time, 1.0, 0.0) };
    let no_range = SelectionSet { grow: None, ..growing(GrowShape::Time, 1.0, 0.0) };
    let cases: [VisualCase; 16] = [
        ("an empty range: a cell of the cursor and no more", growing(GrowShape::Time, 1.0, 0.0), CursorPlace { row: 1, beat: 0.0 }, 0, Some(quarter), region(RegionKind::Char, (1, 1), (0.0, 0.25))),
        ("a range of time over parts", growing(GrowShape::Time, 3.0, 0.0), CursorPlace { row: 1, beat: 0.0 }, 0, Some(quarter), region(RegionKind::Char, (1, 3), (0.0, 0.25))),
        ("a range that ends at the end of the song", growing(GrowShape::Time, 2.0, 128.0), CursorPlace { row: 2, beat: 200.0 }, tick(200), Some(far), region(RegionKind::Char, (2, 2), (128.0, 200.0 + 0.25))),
        ("the later end is the fixed end", growing(GrowShape::Time, 1.0, 8.0), CursorPlace { row: 2, beat: 4.0 }, tick(4), Some(moved_back), region(RegionKind::Char, (1, 2), (4.0, 9.0))),
        ("whole rows need no cell", growing(GrowShape::Rows, 1.0, 0.0), CursorPlace { row: 1, beat: 6.0 }, tick(6), None, region(RegionKind::Line, (1, 1), (0.0, 6.0))),
        ("whole rows over a group", growing(GrowShape::Rows, 3.0, 4.0), CursorPlace { row: 2, beat: 2.0 }, tick(2), None, region(RegionKind::Line, (2, 3), (2.0, 4.0))),
        ("a cell that is not at the later end", growing(GrowShape::Time, 1.0, 0.0), CursorPlace { row: 1, beat: 4.0 }, tick(4), Some(quarter), None),
        ("a cell that holds the later end and starts before it", growing(GrowShape::Time, 1.0, 0.0), CursorPlace { row: 1, beat: 4.0 }, tick(4), Some(TimeCell { at: 0, to: tick(8) }), None),
        ("no cell", growing(GrowShape::Time, 1.0, 0.0), CursorPlace { row: 1, beat: 0.0 }, 0, None, None),
        ("a cell with no length", growing(GrowShape::Time, 1.0, 0.0), CursorPlace { row: 1, beat: 0.0 }, 0, Some(TimeCell { at: 0, to: 0 }), None),
        ("a rectangle", growing(GrowShape::Rectangle, 1.0, 0.0), CursorPlace { row: 2, beat: 0.0 }, 0, Some(quarter), None),
        ("a range that a text object made", made, CursorPlace { row: 1, beat: 0.0 }, 0, Some(quarter), None),
        ("a set with other members", two_members, CursorPlace { row: 1, beat: 0.0 }, 0, Some(quarter), None),
        ("a set of objects", objects, CursorPlace { row: 1, beat: 0.0 }, 0, Some(quarter), None),
        ("a set with no range that grows", no_range, CursorPlace { row: 1, beat: 0.0 }, 0, Some(quarter), None),
        ("a rows range with a cell that is stale still reads", growing(GrowShape::Rows, 2.0, 0.0), CursorPlace { row: 1, beat: 0.0 }, 0, Some(far), region(RegionKind::Line, (1, 2), (0.0, 0.0))),
    ];
    for (name, set, at, tick, cell, want) in cases {
        assert_eq!(Region::of_visual(&set, at, tick, cell), want, "{name}");
    }
}

#[test]
fn whole_rows_over_a_group_cover_the_parts_of_the_group() {
    let ids: Vec<Id> = (1..=4).collect();
    let rows = Region::of_visual(&growing(GrowShape::Rows, 3.0, 0.0), CursorPlace { row: 2, beat: 0.0 }, 0, None).map(|region| region.parts(&ids).to_vec());
    assert_eq!(rows, Some(vec![ids[1], ids[2]]));
}
