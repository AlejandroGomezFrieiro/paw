use serde_json::{Map, Value, json};

use super::{Cursor, FrontendPart, FrontendState, Guard, Payload, Spot};

/// A state with the project, as Lua builds it for a frontend.
fn state(selected: u64, cursor: f64, clip: Option<u64>) -> Map<String, Value> {
    let mut modal = json!({ "mode": "n" });
    if let Some(clip) = clip {
        modal["clip"] = json!(clip);
    }
    let Value::Object(fields) = json!({
        "revision": 7, "playing": false, "modal": modal,
        "project": { "name": "song", "lines": [{ "beat": 0 }] },
        "parts": [{ "id": 1 }, { "id": 2 }], "clips": [{ "id": 9 }],
        "devices": [{ "id": 40 }], "routing": { "output": "master" },
        "selected": selected, "cursor": cursor,
    }) else {
        unreachable!("a json object")
    };
    fields
}

fn guard(scope: &str) -> Guard {
    Guard { scope: Some(scope.to_owned()), message: None }
}

fn views() -> Vec<FrontendPart> {
    vec![
        FrontendPart { id: 1, devices: Payload(json!([{ "id": 40 }])), routing: Payload(json!({ "output": "master" })) },
        FrontendPart { id: 2, devices: Payload(json!({})), routing: Payload(json!({ "output": "bus" })) },
    ]
}

/// The names of the sections of a message, and its number.
fn sections(message: &Value) -> (Vec<String>, u64) {
    let names = message.get("sections").and_then(Value::as_object).map_or_else(Vec::new, |s| s.keys().cloned().collect());
    (names, message["seq"].as_u64().unwrap_or(0))
}

#[test]
fn a_connection_is_sent_only_the_sections_that_changed_and_a_number_for_each_state() {
    let mut frontend = FrontendState::default();
    let first = frontend.push(5, state(1, 0.0, None), 0, None, None).expect("the first state");
    assert_eq!(
        sections(&first),
        (["clips", "devices", "lines", "parts", "project", "routing", "view"].map(String::from).to_vec(), 1),
        "the whole state at once, with no null section"
    );
    assert_eq!(first.get("selected"), None, "the place of the cursor goes in its section");
    assert_eq!(frontend.push(5, state(1, 0.0, None), 0, None, None), None, "nothing new");
    let mut whole = state(1, 0.0, None);
    whole.insert("kinds".to_owned(), json!(["synth"]));
    let kinds = frontend.push(5, whole, 0, None, None).expect("the kinds of device");
    assert_eq!(sections(&kinds), (vec!["kinds".to_owned()], 2));
    assert_eq!(frontend.push(5, state(1, 0.0, None), 0, None, None), None, "a state with no kinds keeps them");
    let moved = frontend.push(5, state(1, 2.0, None), 0, None, None).expect("a new beat");
    assert_eq!(sections(&moved), (vec!["view".to_owned()], 3));
    assert_eq!(moved["sections"]["view"], json!({ "selected": 1, "cursor": 2.0 }));
    let mut tick = state(1, 2.0, None);
    tick.remove("project");
    tick.insert("playing".to_owned(), json!(true));
    let ticked = frontend.push(5, tick, 0, None, None).expect("a field that changed");
    assert_eq!((sections(&ticked), ticked["playing"].clone()), ((Vec::new(), 4), json!(true)));
    assert_eq!(frontend.known(5), 7, "the revision of the last state with the project");
}

#[test]
fn the_kernel_makes_the_state_of_a_move_as_lua_builds_it() {
    // mlua gives a whole Lua number as an integer, and so does the kernel.
    for (beat, cursor) in [(3.0, json!(3)), (3.25, json!(3.25))] {
        let mut frontend = FrontendState::default();
        frontend.push(5, state(1, 0.0, Some(9)), 0, Some(guard("arrange")), None).expect("the first state");
        frontend.set_parts(views());
        let mut lua = FrontendState::default();
        lua.push(5, state(1, 0.0, Some(9)), 0, None, None);
        let spot = Spot { seat: 0, guard: guard("arrange"), cursor: Some(Cursor { part: 2, beat, clip: None }) };
        assert!(frontend.composable(&spot));
        let made = frontend.compose(&spot, 8);
        let mut want = state(2, beat, None);
        want.insert("cursor".to_owned(), cursor);
        want.insert("revision".to_owned(), json!(8));
        want.insert("devices".to_owned(), json!({}));
        want.insert("routing".to_owned(), json!({ "output": "bus" }));
        let built = lua.push(5, want, 0, None, None).expect("the state of the move");
        assert_eq!(made, vec![(5, built)], "the same message as the state that Lua builds, at beat {beat}");
    }
}

#[test]
fn a_move_of_another_seat_changes_only_the_revision() {
    let mut frontend = FrontendState::default();
    frontend.push(5, state(1, 0.0, None), 3, Some(guard("arrange")), None);
    frontend.set_parts(views());
    let spot = Spot { seat: 0, guard: guard("lane"), cursor: Some(Cursor { part: 2, beat: 3.0, clip: None }) };
    assert!(frontend.composable(&spot), "the guard of another seat does not count");
    let made = frontend.compose(&spot, 8);
    assert_eq!(made.len(), 1);
    let (_, message) = &made[0];
    assert_eq!((sections(message), message["revision"].clone()), ((Vec::new(), 2), json!(8)));
}

#[test]
fn the_kernel_leaves_a_move_to_lua_when_what_lua_read_changed() {
    let spot = |scope: &str, part: u64| Spot { seat: 0, guard: guard(scope), cursor: Some(Cursor { part, beat: 1.0, clip: None }) };
    let rows: [(&str, Option<Guard>, bool, Spot, bool); 6] = [
        ("the same guard", Some(guard("arrange")), true, spot("arrange", 2), true),
        ("another scope of the row", Some(guard("arrange")), true, spot("arrange.lane", 2), false),
        ("another message", Some(guard("arrange")), true, Spot { guard: Guard { message: Some(4), ..guard("arrange") }, ..spot("arrange", 2) }, false),
        ("a state that Lua alone can build", None, true, spot("arrange", 2), false),
        ("the parts older than the state", Some(guard("arrange")), false, spot("arrange", 2), false),
        ("a part with no view", Some(guard("arrange")), true, spot("arrange", 3), false),
    ];
    for (what, base, fresh, spot, want) in rows {
        let mut frontend = FrontendState::default();
        frontend.set_parts(views());
        if !fresh {
            frontend.bump();
        }
        frontend.push(5, state(1, 0.0, None), 0, base, None);
        assert_eq!(frontend.composable(&spot), want, "{what}");
    }
}

#[test]
fn the_kernel_leaves_a_move_to_lua_when_a_connection_of_another_seat_is_not_current() {
    let spot = Spot { seat: 0, guard: guard("arrange"), cursor: Some(Cursor { part: 2, beat: 3.0, clip: None }) };
    let rows: [(&str, bool, Option<u64>, bool); 3] = [
        ("a state of the bumps of now and the message of now", false, None, true),
        ("a bump after the push", true, None, false),
        ("another message", false, Some(4), false),
    ];
    for (what, bump_after, message, want) in rows {
        let mut frontend = FrontendState::default();
        frontend.set_parts(views());
        frontend.push(5, state(1, 0.0, None), 0, Some(guard("arrange")), None);
        frontend.push(6, state(1, 0.0, None), 3, Some(guard("arrange")), message);
        if bump_after {
            frontend.bump();
            frontend.set_parts(views());
            frontend.push(5, state(1, 0.0, None), 0, Some(guard("arrange")), None);
        }
        assert_eq!(frontend.composable(&spot), want, "{what}");
    }
}
