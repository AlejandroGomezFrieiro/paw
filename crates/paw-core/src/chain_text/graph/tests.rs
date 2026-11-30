use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use serde_json::json;

use super::*;
use crate::session::{NodePatch, PartChange, PartOpts, WireEnd};

/// A song of four parts: Bass with an EQ, a send into Reverb and the VCA
/// Beat over it, the bus Drums, and Reverb.
struct Mix {
    session: Session,
    bass: Id,
    beat: Id,
}

fn mix() -> Mix {
    let backend = BackendOptions { backend: BackendChoice::Step, ..Default::default() };
    let mut session = Session::new(&backend, Registry::with_builtins()).expect("a session");
    for (stream, control) in [("audio", false), ("midi", false), ("curve", true)] {
        let spec = json!({ "title": stream, "control": control });
        session.doc.kinds.put("stream", stream, Some(spec), Some("paw.streams".into())).expect("a stream kind");
    }
    let mut add = |name: &str| session.doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).expect("a part");
    let (bass, reverb, drums, beat) = (add("Bass"), add("Reverb"), add("Drums"), add("Beat"));
    let role = |role: &str| serde_json::from_value::<NodePatch>(json!({ "role": role })).expect("a patch");
    session.doc.node_set(drums, role("bus")).expect("a bus");
    session.doc.node_set(beat, role("vca")).expect("a VCA");
    session.device_add(bass, "eq", Default::default()).expect("an EQ");
    let send = Send { target: reverb, level: -9.0, pre: false };
    session.doc.part_set(bass, PartChange::Sends(vec![send])).expect("a send");
    let end = |value| serde_json::from_value::<WireEnd>(value).expect("an end");
    session.doc.wire_add(&end(json!({ "node": beat })), &end(json!({ "node": bass, "param": "gain" }))).expect("a VCA wire");
    session.flush();
    session.checkpoint();
    Mix { session, bass, beat }
}

/// The text with each `from` in place of `to`, in order.
fn edited(text: &str, edits: &[(&str, &str)]) -> String {
    edits.iter().fold(text.to_owned(), |text, (from, to)| {
        assert!(text.contains(from), "the text has {from:?}:\n{text}");
        text.replacen(from, to, 1)
    })
}

#[test]
fn the_text_of_a_part_graph_is_its_file_then_the_wires_that_leave_it_and_checks_clean_in_its_context() {
    let Mix { session, bass, beat } = mix();
    let schema = session.chain_schema();
    for (id, want) in [
        (
            bass,
            "chain 2 \"Bass\"\nstrip #1\n  eq #5\nsend #s1 level=-9dB\n#1 -> #s1\n@\"Beat\" -> #1.gain\n#s1 -> @\"Reverb\"\n#1 -> @\"Master\"\n",
        ),
        (beat, "chain 2 \"Beat\"\nvca #4\n#4 -> @\"Bass#1.gain\"\n"),
    ] {
        let text = session.part_graph_text(id).expect("a text");
        assert_eq!(text, want, "the text of part {id}");
        let context = session.part_graph_context(id).expect("a context");
        let linted = chain_syntax::lint_text(&text, &schema, Some(&context));
        let found: Vec<String> = linted.diagnostics.iter().map(|d| format!("{} {}", d.code.as_str(), d.message)).collect();
        assert_eq!(found, Vec::<String>::new(), "the diagnostics of {text}");
    }
}

#[test]
fn an_apply_stores_each_wire_in_the_part_of_its_to_end_says_what_changed_and_is_one_undo_step() {
    let Mix { mut session, bass, .. } = mix();
    let text = session.part_graph_text(bass).expect("a text");
    let before = session.doc.project.clone();
    let text = edited(&text, &[("level=-9dB", "level=-6dB"), ("#1 -> @\"Master\"", "#1 -> @\"Drums\"")]);
    let applied = session.part_graph_apply(bass, &text, false).expect("an apply");
    assert_eq!(applied.message, "Bass: send To Reverb -9 dB to -6 dB; output Master to Drums");
    assert!(applied.applied && !applied.refused, "{applied:?}");
    let drums = session.doc.project.parts.iter().find(|t| t.name == "Drums").expect("Drums").id();
    assert_eq!(session.doc.project.output(bass), Some(drums), "the output of Bass");
    assert!(
        session.doc.project.part(drums).is_some_and(|t| t.graph.wires.iter().any(|w| w.from.end.node() == NodeId::new(bass))),
        "Drums keeps the wire of the output of Bass"
    );
    let again = session.part_graph_apply(bass, &session.part_graph_text(bass).expect("a text"), false).expect("an apply");
    assert_eq!(again.message, "Bass: no change");
    session.checkpoint();
    assert!(session.undo(), "an undo step");
    assert_eq!(session.doc.project.output(bass), before.output(bass), "one undo gives the output back");
    assert_eq!(session.doc.project.sends(bass), before.sends(bass), "one undo gives the send back");
}

#[test]
fn a_line_equal_to_the_default_output_keeps_no_wire() {
    let Mix { mut session, bass, .. } = mix();
    let text = session.part_graph_text(bass).expect("a text");
    let to_drums = edited(&text, &[("#1 -> @\"Master\"", "#1 -> @\"Drums\"")]);
    session.part_graph_apply(bass, &to_drums, false).expect("an apply");
    let back = session.part_graph_apply(bass, &text, false).expect("an apply");
    assert_eq!(back.message, "Bass: output Drums to Master");
    let held = session.doc.project.all_parts().filter(|t| t.id() != bass).flat_map(|t| t.graph.wires.iter()).filter(|w| w.from.end.node() == NodeId::new(bass));
    assert_eq!(held.count(), 0, "no part keeps a wire of the output of Bass");
}

#[test]
fn a_text_that_paw_refuses_changes_nothing_and_gives_the_line_of_each_error() {
    let Mix { mut session, bass, .. } = mix();
    let text = session.part_graph_text(bass).expect("a text");
    let cases = [
        (edited(&text, &[("level=-9dB", "level=-6dB"), ("@\"Master\"", "@\"Drumz\"")]), "line 8: no part or lane \"Drumz\"; nothing changed"),
        (edited(&text, &[("#1 -> @\"Master\"", "#1 -> @\"Reverb\"\n@\"Reverb\" -> #1")]), "line 9: the wires make a cycle: #1 -> #s1 -> @\"Reverb\" -> #1; nothing changed"),
        (format!("{text}#1 -> @\"Drums\"\n"), "line 9: the head plays into one part: line 8 gives its output; nothing changed"),
    ];
    for (text, want) in cases {
        let before = session.part_graph_text(bass).expect("a text");
        let applied = session.part_graph_apply(bass, &text, false).expect("an apply");
        assert_eq!((applied.refused, applied.message.as_str()), (true, want), "the text\n{text}");
        assert_eq!(session.part_graph_text(bass).expect("a text"), before, "nothing changed");
    }
    let reverb = session.part_graph_text(2).expect("a text");
    let applied = session.part_graph_apply(2, &edited(&reverb, &[("#2 -> @\"Master\"", "#2 -> @\"Bass\"")]), false).expect("an apply");
    assert_eq!(applied.message, "line 4: Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed", "a loop through another part");
}

#[test]
fn a_vca_controls_strips_and_buses_and_not_a_vca() {
    let Mix { mut session, beat, .. } = mix();
    let text = session.part_graph_text(beat).expect("a text");
    let applied = session.part_graph_apply(beat, &format!("{text}#4 -> @\"Drums#3.gain\"\n"), false).expect("an apply");
    assert_eq!(applied.message, "Beat: Drums under VCA Beat");
    let bass = session.part_graph_text(1).expect("a text");
    let applied = session.part_graph_apply(1, &edited(&bass, &[("@\"Beat\" -> #1.gain", "@\"Drums\" -> #1.gain")]), false).expect("an apply");
    assert!(applied.refused && applied.message.starts_with("line 6: "), "{applied:?}");
}

#[test]
fn a_vca_over_a_vca_is_refused_and_changes_nothing() {
    let Mix { mut session, beat, .. } = mix();
    let role = serde_json::from_value::<NodePatch>(json!({ "role": "vca" })).expect("a patch");
    let other = session.doc.part_add(PartOpts { name: Some("Ride".into()), ..PartOpts::default() }).expect("a part");
    session.doc.node_set(other, role).expect("a VCA");
    session.flush();
    session.checkpoint();
    let text = session.part_graph_text(beat).expect("a text");
    let applied = session.part_graph_apply(beat, &format!("{text}#{beat} -> @\"Ride#{other}.gain\"\n"), false).expect("an apply");
    assert_eq!(applied.message, "line 4: a VCA controls strips and buses, not the VCA Ride; nothing changed");
    assert_eq!(session.part_graph_text(beat).expect("a text"), text, "nothing changed");
}

#[test]
fn the_text_keeps_the_side_chain_bypass_and_offline_of_a_device_and_an_apply_of_it_gives_them_back() {
    let Mix { mut session, bass, .. } = mix();
    let drums = session.doc.project.parts.iter().find(|t| t.name == "Drums").expect("Drums").id();
    let compressor = session.device_add(bass, "compressor", Default::default()).expect("a compressor");
    let patch = serde_json::from_value(json!({ "sidechain": drums, "sidechain_pre": true, "bypass": true })).expect("a patch");
    session.doc.device_patch(compressor, patch).expect("a side-chain");
    let text = session.part_graph_text(bass).expect("a text");
    let line = format!("  compressor #{compressor} bypass=on key=@\"Drums\" key_pre=on\n");
    assert!(text.contains(&line), "the line of the compressor in\n{text}");
    let schema = crate::chain_schema::with_device_fields(session.chain_schema());
    let context = session.part_graph_context(bass).expect("a context");
    let found: Vec<String> = chain_syntax::lint_text(&text, &schema, Some(&context)).diagnostics.iter().map(|d| d.message.clone()).collect();
    assert_eq!(found, Vec::<String>::new(), "the diagnostics of {text}");

    let plain = edited(&text, &[(" bypass=on key=@\"Drums\" key_pre=on", "")]);
    let applied = session.part_graph_apply(bass, &plain, false).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{compressor} listens to no part; #{compressor} bypass off; #{compressor} key_pre off"));
    let device = session.doc.project.device(compressor).expect("the compressor");
    assert_eq!((device.sidechain, device.bypass, device.sidechain_pre), (None, false, false), "the fields are gone");

    let back = session.part_graph_apply(bass, &text, false).expect("an apply");
    assert_eq!(back.message, format!("Bass: #{compressor} listens to Drums; #{compressor} bypass on; #{compressor} key_pre on"));
    assert_eq!(session.part_graph_text(bass).expect("a text"), text, "the text after the round trip");
    let again = session.part_graph_apply(bass, &text, false).expect("an apply");
    assert_eq!(again.message, "Bass: no change");
}

#[test]
fn a_side_chain_in_the_text_that_makes_a_loop_is_refused_with_the_names_of_the_parts() {
    let Mix { mut session, bass, .. } = mix();
    let compressor = session.device_add(bass, "compressor", Default::default()).expect("a compressor");
    let text = session.part_graph_text(bass).expect("a text");
    let keyed = edited(&text, &[(&format!("compressor #{compressor}"), &format!("compressor #{compressor} key=@\"Reverb\""))]);
    let applied = session.part_graph_apply(bass, &keyed, false).expect("an apply");
    assert_eq!(
        (applied.refused, applied.message.as_str()),
        (true, "line 4: a side-chain from Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed"),
        "a key from the part that Bass sends to"
    );
    assert_eq!(session.part_graph_text(bass).expect("a text"), text, "nothing changed");
}
