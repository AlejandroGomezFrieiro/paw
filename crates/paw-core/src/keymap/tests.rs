use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::clipfile::TPQ;
use crate::model::{Clip, Id, Part, Project};
use crate::view_state::{Cursor, SeatId};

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

fn native(rows: &[Id], master: Option<Id>) -> Native {
    Native {
        scopes: vec!["global".into()],
        rows: rows.to_vec(),
        parts: rows.to_vec(),
        master,
        hint_delay: 500.0,
        wait_draws_all: false,
        nest: None,
        view: "arrange".into(),
        window: 1,
        origin: Some(0.0),
    }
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
    map.seats.set_native(SEAT, Some(native(&[1, 2], None)));
    map
}

/// What the kernel did with each key, in short: `run <action> <count>`,
/// `wait`, `drop`, `lua`.
fn feed_all(map: &mut Keymap, typed: &[&str]) -> Vec<String> {
    typed
        .iter()
        .map(|key| match map.feed(SEAT, key, 0.0) {
            Fed::Runs { action, .. } => {
                let typed = map.seats.ran(SEAT);
                format!("run {action:?} {:?} after {:?}", typed.count, typed.keys)
            }
            Fed::Waits { .. } => "wait".into(),
            Fed::Dropped { .. } => "drop".into(),
            Fed::Lua => "lua".into(),
            Fed::Operates { operator, target } => {
                let typed = map.seats.ran(SEAT);
                let target = match target {
                    Target::Rows => "rows".to_owned(),
                    Target::Motion(action, _) => format!("{action:?}"),
                    Target::Lua(binding) => format!("lua {}", binding.id),
                };
                format!("operator {} on {target} {:?} after {:?}", operator.id, typed.times(), typed.keys_typed(key))
            }
        })
        .collect()
}

/// The keys, the count and the time of the hint that wait for Lua.
type Left = Option<(Vec<String>, Option<u32>, Option<f64>)>;

/// A case of the keys of a seat: its name, the keys typed, what the kernel
/// did with each key, and the keys that wait for Lua at the end.
type Typed<'a> = (&'a str, &'a [&'a str], &'a [&'a str], Left);

fn left(map: &mut Keymap) -> Left {
    map.seats.take_typing(SEAT).map(|typing| (typing.keys, typing.count, typing.hint_at))
}

#[test]
fn a_key_goes_to_the_kernel_or_to_lua_by_the_keys_that_wait() {
    let cases: [Typed; 9] = [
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
        ("a register is for Lua", &["\""], &["lua"], None),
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
    let rows = native(&[1, 2, 3], Some(master));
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
    for (name, action, count, from, want) in cases {
        let moved = action.run(count, from, &rows, &song).map(|moved| moved.cursor);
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
    let rows = native(&[1, 2], None);
    let from = Cursor { tick: 0, want: 960, ..at(1, 0) };
    let moved = Action::Down.run(None, from, &rows, &project(&[])).map(|moved| moved.cursor);
    assert_eq!(moved, Some(Cursor { tick: 960, want: 960, ..at(2, 0) }));
    assert_eq!(Action::Down.run(None, at(3, 0), &rows, &project(&[])), None, "a part off the rows is for Lua");
}

#[test]
fn an_operator_waits_in_the_kernel_for_its_region() {
    let cases: [Typed; 6] = [
        ("the key again gives whole rows", &["d", "d"], &["wait", "operator 4 on rows None after [\"d\", \"d\"]"], None),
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
