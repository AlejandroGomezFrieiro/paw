use paw_engine::Registry;
use paw_engine::backend::BackendChoice;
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
    let mut session = Session::for_test(BackendChoice::Step, Registry::with_builtins());
    for (stream, control) in [("audio", false), ("midi", false), ("curve", true), ("state", true)] {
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

fn forced() -> GraphApplyOptions {
    GraphApplyOptions { force: true, ..GraphApplyOptions::default() }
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
            "chain 2 \"Bass\" rev=\"7eabdb37\"\nstrip #1\n  eq #5\nsend #s1 level=-9dB\n#1 -> #s1\n@\"Beat\" -> #1.gain\n#s1 -> @\"Reverb\"\n#1 -> @\"Master\"\n",
        ),
        (beat, "chain 2 \"Beat\" rev=\"3b0dffa0\"\nvca #4\n#4 -> @\"Bass#1.gain\"\n"),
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
    let applied = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: send To Reverb -9 dB to -6 dB; output Master to Drums");
    assert!(applied.applied && !applied.refused, "{applied:?}");
    let drums = session.doc.project.parts.iter().find(|t| t.name == "Drums").expect("Drums").id();
    assert_eq!(session.doc.project.output(bass), Some(drums), "the output of Bass");
    assert!(
        session.doc.project.part(drums).is_some_and(|t| t.graph.wires.iter().any(|w| w.from.end.node() == NodeId::new(bass))),
        "Drums keeps the wire of the output of Bass"
    );
    let again = session.part_graph_apply(bass, &session.part_graph_text(bass).expect("a text"), GraphApplyOptions::default()).expect("an apply");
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
    session.part_graph_apply(bass, &to_drums, GraphApplyOptions::default()).expect("an apply");
    let back = session.part_graph_apply(bass, &text, forced()).expect("an apply");
    assert_eq!(back.message, "Bass: output Drums to Master");
    let held = session.doc.project.all_parts().filter(|t| t.id() != bass).flat_map(|t| t.graph.wires.iter()).filter(|w| w.from.end.node() == NodeId::new(bass));
    assert_eq!(held.count(), 0, "no part keeps a wire of the output of Bass");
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
    let applied = session.part_graph_apply(bass, &plain, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{compressor} listens to no part; #{compressor} bypass off; #{compressor} key_pre off"));
    let device = session.doc.project.device(compressor).expect("the compressor");
    assert_eq!((device.sidechain, device.bypass, device.sidechain_pre), (None, false, false), "the fields are gone");

    let back = session.part_graph_apply(bass, &text, forced()).expect("an apply");
    assert_eq!(back.message, format!("Bass: #{compressor} listens to Drums; #{compressor} bypass on; #{compressor} key_pre on"));
    assert_eq!(session.part_graph_text(bass).expect("a text"), text, "the text after the round trip");
    let again = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(again.message, "Bass: no change");
}

#[test]
fn a_key_from_the_chain_in_the_text_is_a_tap_and_the_text_gives_it_back_and_refuses_a_later_node() {
    let Mix { mut session, bass, .. } = mix();
    let eq = session.doc.project.part(bass).expect("Bass").devices()[0].id;
    let compressor = session.device_add(bass, "compressor", Default::default()).expect("a compressor");
    let text = session.part_graph_text(bass).expect("a text");
    let tapped = |from: &str| edited(&text, &[(&format!("compressor #{compressor}"), &format!("compressor #{compressor} key={from}"))]);
    let tap = |session: &Session| session.doc.project.part(bass).expect("Bass").chain().and_then(|c| c.tap_of(DeviceId::new(compressor)).cloned());

    let applied = session.part_graph_apply(bass, &tapped(&format!("@{eq}")), GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{compressor} takes its key from @{eq}"));
    assert_eq!(tap(&session).map(|t| t.from), Some(Some(NodeId::new(eq))), "the tap of the EQ");
    assert!(session.part_graph_text(bass).expect("a text").contains(&format!("compressor #{compressor} key=@{eq}")), "the text gives it back");

    let applied = session.part_graph_apply(bass, &tapped("@in"), forced()).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{compressor} takes its key from @in"));
    assert_eq!(tap(&session).map(|t| t.from), Some(None), "the tap of the input");

    let later = session.part_graph_apply(bass, &tapped(&format!("@{compressor}")), forced()).expect("an apply");
    assert!(later.refused, "a node cannot listen to itself: {}", later.message);
    assert_eq!(tap(&session).map(|t| t.from), Some(None), "the refusal changes nothing");

    let both = session.part_graph_apply(bass, &edited(&tapped("@in"), &[(" key=@in", " key=@in key=@\"Drums\"")]), forced()).expect("an apply");
    assert!(both.refused, "one key only: {}", both.message);

    let applied = session.part_graph_apply(bass, &text, forced()).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{compressor} takes its key from no node"));
    assert_eq!(tap(&session), None, "no key field, no tap");
}

/// Bass of [`mix`] with a MIDI clip on its first lane, `Notes`, and the producer
/// kind `drop2`, which reads notes and makes notes.
fn with_notes() -> (Mix, Id) {
    let mut mix = mix();
    let spec = json!({ "title": "Drop 2", "tier": "bake" });
    mix.session.doc.kinds.put("producer", "drop2", Some(spec), Some("paw.producers".into())).expect("a producer kind");
    let clip = mix.session.clip_add(mix.bass, crate::session::ClipOpts { length: Some(4.0), ..Default::default() }).expect("a clip");
    mix.session.flush();
    mix.session.checkpoint();
    (mix, clip)
}

#[test]
fn a_producer_and_its_store_wire_apply_as_one_undo_step_and_print_back_as_written() {
    let (Mix { mut session, bass, .. }, _) = with_notes();
    let text = session.part_graph_text(bass).expect("a text");
    let wanted = format!("{text}producer drop2 #p1 spread=2 seed=7\n\"Notes\" -> #p1\n#p1 => \"Voicing\"\n");
    let applied = session.part_graph_apply(bass, &wanted, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: producer #p1 drop2; new lane Voicing, which #p1 drop2 feeds", "{applied:?}");
    let lanes: Vec<String> = session.doc.project.part(bass).expect("Bass").clip_lanes().map(|l| l.name.clone()).collect();
    assert_eq!(lanes, ["Notes", "Voicing"], "the store wire made the lane");
    let printed = session.part_graph_text(bass).expect("a text");
    assert!(printed.contains("producer drop2 #p1 spread=2 seed=7\n"), "{printed}");
    assert!(printed.contains("\"Notes\" -> #p1\n#p1 => \"Voicing\"\n"), "{printed}");
    let again = session.part_graph_apply(bass, &printed, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(again.message, "Bass: no change");
    session.checkpoint();
    assert!(session.undo(), "an undo step");
    let t = session.doc.project.part(bass).expect("Bass");
    assert_eq!((t.graph.producers().count(), t.clip_lanes().count()), (0, 1), "one undo takes the producer and its lane away");
}

#[test]
fn a_producer_that_paw_refuses_changes_nothing_and_says_why() {
    let (Mix { mut session, bass, .. }, _) = with_notes();
    let text = session.part_graph_text(bass).expect("a text");
    let cases = [
        ("producer drop2 #p1\n\"Chords\" -> #p1\n", "drop2 reads \"Chords\", which is not a lane of Bass"),
        ("producer drop2 #p1\n#p1 -> \"Voicing\"\n", "a wire into a lane is `=>`"),
        ("producer drop2 #p1\n#p1 => \"A\"\n#p1 => \"B\"\n", "keeps its result in one lane"),
        ("producer drop2 #x\n", "a producer of a part graph is `#p1`"),
    ];
    for (more, want) in cases {
        let applied = session.part_graph_apply(bass, &format!("{text}{more}"), GraphApplyOptions::default()).expect("an apply");
        assert!(applied.refused && applied.message.contains(want), "{more}: {applied:?}");
        assert_eq!(session.doc.project.part(bass).expect("Bass").graph.producers().count(), 0, "nothing changed");
    }
}

#[test]
fn a_detach_cuts_the_store_wire_and_a_lane_with_no_provenance_says_so() {
    let (Mix { mut session, bass, .. }, _) = with_notes();
    let text = session.part_graph_text(bass).expect("a text");
    session.part_graph_apply(bass, &format!("{text}producer drop2 #p1\n\"Notes\" -> #p1\n#p1 => \"Voicing\"\n"), GraphApplyOptions::default()).expect("an apply");
    let lanes: Vec<Id> = session.doc.project.part(bass).expect("Bass").clip_lanes().map(|l| l.id.get()).collect();
    let error = session.doc.lane_detach(lanes[0]).expect_err("Notes has no provenance");
    assert_eq!(error.to_string(), "the lane Notes has no provenance: no producer feeds it, and no take of its clips was derived or rendered");
    let detached = session.doc.lane_detach(lanes[1]).expect("a detach");
    assert_eq!(detached, crate::session::Detached { producer: Some("#p1 drop2".into()), takes: 0 });
    let t = session.doc.project.part(bass).expect("Bass");
    let (_, producer) = t.graph.producers().next().expect("the producer stays");
    assert_eq!((producer.store.is_none(), t.clip_lanes().count()), (true, 2), "the lane stays, with no store wire");
}

#[test]
fn the_text_has_the_wire_of_each_curve_lane_an_apply_keeps_it_and_refuses_to_move_it() {
    let Mix { mut session, bass, .. } = mix();
    let eq = session.doc.project.part(bass).expect("Bass").devices()[0].id;
    for opts in [json!({ "target": "volume" }), json!({ "target": "param", "device": eq, "param": "b1_freq" })] {
        session.lane_add(bass, serde_json::from_value(opts).expect("lane options")).expect("a lane");
    }
    session.flush();
    session.checkpoint();
    let text = session.part_graph_text(bass).expect("a text");
    let want = "chain 2 \"Bass\" rev=b0151bdd\nstrip #1\n  eq #5\nsend #s1 level=-9dB\n\"Volume\" -> #1.gain\n\"eq b1_freq\" -> #5.b1_freq\n#1 -> #s1\n";
    assert!(text.starts_with(want), "the lines of the lanes after the nodes:\n{text}");
    let context = session.part_graph_context(bass).expect("a context");
    let linted = chain_syntax::lint_text(&text, &session.chain_schema(), Some(&context));
    let found: Vec<String> = linted.diagnostics.iter().map(|d| format!("{} {}", d.code.as_str(), d.message)).collect();
    assert_eq!(found, Vec::<String>::new(), "the diagnostics of {text}");
    let wires = session.doc.project.part(bass).expect("Bass").graph.lane_wires.clone();
    let same = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(same.message, "Bass: no change");
    let without = edited(&text, &[("\"Volume\" -> #1.gain\n", "")]);
    let kept = session.part_graph_apply(bass, &without, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(kept.message, "Bass: no change", "a line that is not there keeps the wire");
    let moved = edited(&text, &[("\"Volume\" -> #1.gain", "\"Volume\" -> #1.pan")]);
    let refused = session.part_graph_apply(bass, &moved, GraphApplyOptions::default()).expect("an apply");
    assert!(refused.refused, "{refused:?}");
    assert_eq!(
        refused.message,
        "line 5: the text cannot move the wire of a lane yet: keep the line `\"Volume\" -> #1.gain`, or delete the line to keep the wire as it is; nothing changed"
    );
    assert_eq!(session.doc.project.part(bass).expect("Bass").graph.lane_wires, wires, "the wires as they were");
}

#[test]
fn a_state_lane_has_its_wire_into_the_state_port_of_its_device() {
    let Mix { mut session, bass, .. } = mix();
    let eq = session.doc.project.part(bass).expect("Bass").devices()[0].id;
    session.lane_add(bass, serde_json::from_value(json!({ "target": "state", "device": eq })).expect("lane options")).expect("a lane");
    session.flush();
    session.checkpoint();
    let text = session.part_graph_text(bass).expect("a text");
    let name = session.doc.project.part(bass).expect("Bass").curve_lanes().next().expect("the lane").name.clone();
    let line = format!("\"{name}\" -> #5.state\n");
    assert!(text.contains(&line), "the line {line:?} in\n{text}");
    let context = session.part_graph_context(bass).expect("a context");
    let linted = chain_syntax::lint_text(&text, &session.chain_schema(), Some(&context));
    let found: Vec<String> = linted.diagnostics.iter().map(|d| format!("{} {}", d.code.as_str(), d.message)).collect();
    assert_eq!(found, Vec::<String>::new(), "the diagnostics of {text}");
    let same = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(same.message, "Bass: no change");
}

#[test]
fn a_store_wire_makes_its_lane_of_clips_above_the_curve_lanes_and_refuses_a_curve_lane() {
    let Mix { mut session, bass, .. } = mix();
    let spec = json!({ "title": "Drop 2", "tier": "bake" });
    session.doc.kinds.put("producer", "drop2", Some(spec), Some("paw.producers".into())).expect("a producer kind");
    session.clip_add(bass, crate::session::ClipOpts { length: Some(4.0), ..Default::default() }).expect("a clip");
    session.lane_add(bass, serde_json::from_value(json!({ "target": "volume" })).expect("lane options")).expect("a lane");
    session.flush();
    session.checkpoint();
    let text = session.part_graph_text(bass).expect("a text");
    let applied = session.part_graph_apply(bass, &format!("{text}producer drop2 #p1\n\"Notes\" -> #p1\n#p1 => \"Voicing\"\n"), GraphApplyOptions::default()).expect("an apply");
    assert!(applied.applied, "{applied:?}");
    let names = |session: &Session| -> Vec<String> {
        session.doc.project.part(bass).expect("Bass").lanes.iter().map(|lane| lane.name().to_owned()).collect()
    };
    assert_eq!(names(&session), ["Notes", "Voicing", "Volume"], "the new lane of clips after the lanes of clips");
    let text = session.part_graph_text(bass).expect("a text");
    let into_volume = edited(&text, &[("#p1 => \"Voicing\"", "#p1 => \"Volume\"")]);
    let refused = session.part_graph_apply(bass, &into_volume, GraphApplyOptions::default());
    let said = match refused {
        Ok(result) => {
            assert!(!result.applied, "{result:?}");
            result.message
        }
        Err(err) => format!("{err:#}"),
    };
    assert_eq!(said, "line 10: \"Volume\" takes curve, and `#p1` gives midi; nothing changed");
    let spec = json!({ "title": "Swell", "tier": "bake", "ports": [{ "port": "out", "type": "curve", "out": true }] });
    session.doc.kinds.put("producer", "swell", Some(spec), Some("paw.producers".into())).expect("a producer kind");
    let swell = format!("{text}producer swell #p2\n#p2 => \"Volume\"\n");
    let refused = session.part_graph_apply(bass, &swell, GraphApplyOptions::default()).expect("an apply");
    assert!(!refused.applied, "{refused:?}");
    assert_eq!(
        refused.message,
        "line 1: #p2 swell keeps its result in \"Volume\", a curve or state lane of Bass: a producer keeps its result in a lane of clips; nothing changed"
    );
    assert_eq!(names(&session), ["Notes", "Voicing", "Volume"], "the lanes as they were");
}

/// The session of `mix` with two audio lanes on Bass, Gtr and Room, and
/// the id of Room.
fn two_audio_lanes(session: &mut Session, bass: Id) -> crate::model::LaneId {
    use crate::model::arm::Records;
    use crate::model::{ClipLane, LaneId, TakeId};
    let room = LaneId::new(900);
    session
        .doc
        .edit(|p| {
            let part = p.part_in(bass)?;
            for (lane, take, name) in [(LaneId::new(901), TakeId::new(902), "Gtr"), (room, TakeId::new(903), "Room")] {
                let mut new = ClipLane::new(lane, take, Records::Audio.kind());
                new.name = name.into();
                part.lanes.push(new.into());
            }
            Ok(())
        })
        .expect("two audio lanes");
    room
}

#[test]
fn the_text_prints_a_lane_strip_and_an_apply_changes_it_and_takes_it_away() {
    let Mix { mut session, bass, .. } = mix();
    let room = two_audio_lanes(&mut session, bass);
    let patch = serde_json::from_value(json!({ "strip": true })).expect("a patch");
    session.doc.clip_lane_set(room.get(), patch).expect("a lane strip");
    let text = without_rev(&session.part_graph_text(bass).expect("a text"));
    for line in ["strip #l1\n", "\"Gtr\" -> #1\n", "\"Room\" -> #l1\n", "#l1 -> #1\n"] {
        assert!(text.contains(line), "the text has {line:?}:\n{text}");
    }
    let context = session.part_graph_context(bass).expect("a context");
    let linted = chain_syntax::lint_text(&text, &session.chain_schema(), Some(&context));
    let found: Vec<String> = linted.diagnostics.iter().map(|d| format!("{} {}", d.code.as_str(), d.message)).collect();
    assert_eq!(found, Vec::<String>::new(), "the diagnostics of {text}");
    let louder = edited(&text, &[("strip #l1\n", "strip #l1 gain=-3dB\n")]);
    let applied = session.part_graph_apply(bass, &louder, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: Room strip: gain 0 dB to -3 dB");
    let head = edited(&louder, &[("strip #l1 gain=-3dB\n", ""), ("\"Room\" -> #l1\n", "\"Room\" -> #1\n"), ("#l1 -> #1\n", "")]);
    let applied = session.part_graph_apply(bass, &head, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: Room: into the head");
    assert_eq!(session.doc.project.part(bass).expect("Bass").lane_strips().count(), 0, "the lane strip is gone");
    let back = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(back.message, "Bass: Room: a strip of its own");
}

#[test]
fn a_further_output_pair_is_a_field_of_its_device_and_deleting_the_field_gives_the_pair_back_in_one_undo_step() {
    let Mix { mut session, bass, .. } = mix();
    let reverb = session.doc.project.parts.iter().find(|t| t.name == "Reverb").expect("Reverb").id();
    let kit = session.device_add(bass, "drums", Default::default()).expect("a kit");
    session.doc.device_patch(kit, serde_json::from_value(json!({ "outputs": { "2": reverb } })).expect("a patch")).expect("a pair into Reverb");
    session.flush();
    session.checkpoint();
    let text = session.part_graph_text(bass).expect("a text");
    let line = format!("  drums #{kit} out2=@\"Reverb\"\n");
    assert!(text.contains(&line), "the line of the kit in\n{text}");
    let schema = crate::chain_schema::with_device_fields(session.chain_schema());
    let context = session.part_graph_context(bass).expect("a context");
    let found: Vec<String> = chain_syntax::lint_text(&text, &schema, Some(&context)).diagnostics.iter().map(|d| d.message.clone()).collect();
    assert_eq!(found, Vec::<String>::new(), "the diagnostics of {text}");

    let plain = edited(&text, &[(" out2=@\"Reverb\"", "")]);
    let applied = session.part_graph_apply(bass, &plain, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{kit} out2 plays into no part"));
    assert!(session.doc.project.device(kit).expect("the kit").outputs.is_empty(), "the pair plays on the kit's own part again");
    assert!(session.undo(), "an undo step");
    assert_eq!(session.doc.project.device(kit).expect("the kit").outputs.get(&2), Some(&reverb), "one undo gives the route back");

    let drums = session.doc.project.parts.iter().find(|t| t.name == "Drums").expect("Drums").id();
    let moved = edited(&text, &[("out2=@\"Reverb\"", "out3=@\"Drums\"")]);
    let applied = session.part_graph_apply(bass, &moved, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, format!("Bass: #{kit} out3 plays into Drums; #{kit} out2 plays into no part"));
    assert_eq!(session.doc.project.device(kit).expect("the kit").outputs.get(&3), Some(&drums), "pair 3 plays into Drums");
    let now = session.part_graph_text(bass).expect("a text");
    let own = edited(&now, &[("out3=@\"Drums\"", "out3=@\"Bass\"")]);
    let applied = session.part_graph_apply(bass, &own, GraphApplyOptions::default()).expect("an apply");
    assert!(applied.refused && applied.message.contains("own part"), "{}", applied.message);
}

#[test]
fn a_fresh_chain_apply_of_a_part_graph_takes_the_inserts_of_its_head_and_a_plain_one_is_refused() {
    let Mix { mut session, .. } = mix();
    let reverb = session.doc.project.parts.iter().find(|t| t.name == "Reverb").expect("Reverb").id();
    let owner = OwnerRef::Part(PartId::new(reverb));
    let text = "chain 2 \"Amp\"\nstrip #9\n  gain gain=-6dB bypass=on key=@\"Drums\"\n  eq offline=on\n#9 -> @\"Master\"\n";

    let plain = session.chain_apply(owner, text, crate::chain_text::ChainApplyOptions::default()).expect("an apply");
    assert!(plain.refused && !plain.applied, "{plain:?}");
    assert_eq!(plain.message, "a text of version 2 is the part graph of a part: apply it with paw.api.part_graph_apply; nothing changed");

    let options = crate::chain_text::ChainApplyOptions { fresh: true, ..Default::default() };
    let fresh = session.chain_apply(owner, text, options).expect("an apply");
    assert!(fresh.applied, "{fresh:?}");
    let devices: Vec<(String, bool, bool, Option<u64>)> = session
        .doc
        .project
        .part(reverb)
        .expect("Reverb")
        .devices()
        .iter()
        .map(|device| (device.kind.clone(), device.bypass, device.offline, device.sidechain))
        .collect();
    assert_eq!(devices, [("gain".to_owned(), true, false, None), ("eq".to_owned(), false, true, None)], "the inserts with their switches and no key");
}

#[test]
fn a_fresh_chain_apply_of_a_part_graph_gives_the_switches_to_the_devices_inside_the_branches_of_a_split() {
    let Mix { mut session, .. } = mix();
    let reverb = session.doc.project.parts.iter().find(|t| t.name == "Reverb").expect("Reverb").id();
    let owner = OwnerRef::Part(PartId::new(reverb));
    let text = "chain 2 \"Amp\"\nstrip #9\n  gain\n  layer\n    | Dry\n      eq bypass=on\n    | Wet\n      gain offline=on\n      eq\n  compressor bypass=on\n#9 -> @\"Master\"\n";
    let options = crate::chain_text::ChainApplyOptions { fresh: true, ..Default::default() };
    let applied = session.chain_apply(owner, text, options).expect("an apply");
    assert!(applied.applied, "{applied:?}");
    let devices: Vec<(String, bool, bool)> = session
        .doc
        .project
        .part(reverb)
        .expect("Reverb")
        .devices()
        .iter()
        .map(|device| (device.kind.clone(), device.bypass, device.offline))
        .collect();
    let want = [("gain", false, false), ("eq", true, false), ("gain", false, true), ("eq", false, false), ("compressor", true, false)];
    let want: Vec<(String, bool, bool)> = want.iter().map(|(kind, bypass, offline)| ((*kind).to_owned(), *bypass, *offline)).collect();
    assert_eq!(devices, want, "each device of the text with its switches, in the order of the text");
}

/// Bass of [`mix`] with its EQ and a compressor in the rack Glue, the
/// first instance of the linked rack of that name. Gives the session, the
/// part and the id of the rack.
fn glued() -> (Session, Id, NodeId) {
    let Mix { mut session, bass, .. } = mix();
    let owner = OwnerRef::Part(PartId::new(bass));
    let compressor = session.device_add(bass, "compressor", Default::default()).expect("a compressor");
    let eq = session.doc.project.part(bass).expect("Bass").devices()[0].id;
    let wrap = crate::session::WrapOpts { name: Some("Glue".into()), ..Default::default() };
    let rack = session.doc.chain_wrap(owner, &[NodeId::new(eq), NodeId::new(compressor)], "chain", wrap).expect("a rack");
    session.doc.rack_define(owner, rack, "Glue").expect("a linked rack");
    session.flush();
    session.checkpoint();
    (session, bass, rack)
}

/// The keys that the linked rack `rack` of `part` keeps, or none when it
/// is not linked.
fn kept(session: &Session, part: Id, rack: NodeId) -> Option<Vec<String>> {
    let keys = session.doc.project.rack_overrides(OwnerRef::Part(PartId::new(part)), rack).ok()?;
    Some(keys.iter().map(ToString::to_string).collect())
}

/// The text `text` with no `rev` in its header, as a hand-written text
/// that applies at any time.
fn without_rev(text: &str) -> String {
    let (head, rest) = text.split_once('\n').unwrap_or((text, ""));
    let head = head.split(' ').filter(|word| !word.starts_with("rev=")).collect::<Vec<_>>().join(" ");
    format!("{head}\n{rest}")
}

#[test]
fn a_linked_rack_is_its_link_and_what_it_keeps_and_reads_back_as_the_same_text() {
    let (mut session, bass, rack) = glued();
    let text = without_rev(&session.part_graph_text(bass).expect("a text"));
    assert!(text.contains("  rack #9 \"Glue\" link \"Glue\"\n    eq #5\n    compressor #6\n"), "{text}");

    let text = edited(
        &text,
        &[("link \"Glue\"", "link \"Glue\" gain=-2dB keeps gain"), ("compressor #6", "compressor #6 ratio=3 keeps ratio")],
    );
    let applied = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: changed #6 ratio 2 to 3; changed what rack #9 keeps of Glue; changed rack #9");
    assert_eq!(kept(&session, bass, rack).expect("a link").len(), 2, "the rack keeps its gain and the ratio");
    assert_eq!(without_rev(&session.part_graph_text(bass).expect("a text")), text, "the text prints as it was written");
    let again = session.part_graph_apply(bass, &text, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(again.message, "Bass: no change");

    let fewer = edited(&text, &[(" keeps ratio", "")]);
    let applied = session.part_graph_apply(bass, &fewer, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: changed what rack #9 keeps of Glue");
    assert_eq!(kept(&session, bass, rack).expect("a link").len(), 1, "the rack keeps its gain only");

    session.checkpoint();
    let unlinked = edited(&fewer, &[(" link \"Glue\"", ""), (" keeps gain", "")]);
    let applied = session.part_graph_apply(bass, &unlinked, GraphApplyOptions::default()).expect("an apply");
    assert_eq!(applied.message, "Bass: unlinked rack #9 from Glue");
    assert_eq!(kept(&session, bass, rack), None, "the rack is a plain rack");
    assert_eq!(without_rev(&session.part_graph_text(bass).expect("a text")), unlinked);
    session.checkpoint();
    assert!(session.undo(), "an undo step");
    assert_eq!(kept(&session, bass, rack).map(|keys| keys.len()), Some(1), "one undo gives the link back");
}

#[test]
fn a_text_keeps_a_link_and_does_not_make_one() {
    let (mut session, bass, _) = glued();
    let text = session.part_graph_text(bass).expect("a text");
    for (from, to, why) in [
        ("link \"Glue\"", "link \"Wide\"", "line 3: this rack follows Glue, and a text cannot link it to Wide"),
        ("    compressor #6\n", "    compressor #6\n  rack link \"Glue\"\n", "line 6: a text keeps the link of a rack and does not make one"),
    ] {
        let applied = session.part_graph_apply(bass, &edited(&text, &[(from, to)]), GraphApplyOptions::default()).expect("an answer");
        assert!(applied.refused && applied.message.contains(why), "{from:?}: {applied:?}");
    }
    assert_eq!(session.part_graph_text(bass).expect("a text"), text, "nothing changed");
}

#[test]
fn a_fresh_chain_apply_of_a_text_with_a_further_output_pair_keeps_no_route_and_no_parameter_of_that_name() {
    let Mix { mut session, .. } = mix();
    let reverb = session.doc.project.parts.iter().find(|t| t.name == "Reverb").expect("Reverb").id();
    let owner = OwnerRef::Part(PartId::new(reverb));
    let text = "chain 2 \"Kit\"\nstrip #9\n  drums out2=@\"Drums\" out3=@\"Bass\"\n#9 -> @\"Master\"\n";
    let options = crate::chain_text::ChainApplyOptions { fresh: true, ..Default::default() };
    let applied = session.chain_apply(owner, text, options).expect("an apply");
    assert!(applied.applied, "{applied:?}");
    let kit = session.doc.project.part(reverb).expect("Reverb").devices().iter().find(|d| d.kind == "drums").cloned().expect("a kit");
    assert!(kit.outputs.is_empty(), "a route to another part is not copied: {:?}", kit.outputs);
    assert!(!kit.params.keys().any(|key| key.starts_with("out")), "no parameter named out2: {:?}", kit.params);
}

#[test]
fn a_further_pair_that_a_running_device_does_not_have_is_refused_with_its_count() {
    let Mix { mut session, bass, .. } = mix();
    let kit = session.device_add(bass, "drums", Default::default()).expect("a kit");
    let comp = session.device_add(bass, "compressor", Default::default()).expect("a compressor");
    session.flush();
    assert!(session.check_pairs(kit, [2, 7]).is_ok(), "the kit has seven pairs");
    let kit_error = session.check_pairs(kit, [8]).expect_err("a pair too many");
    assert_eq!(format!("{kit_error:#}"), "drums has 7 pairs; out8 is not one");
    let comp_error = session.check_pairs(comp, [2]).expect_err("a second pair");
    assert_eq!(format!("{comp_error:#}"), "compressor has 1 pair; out2 is not one");
}

/// What a row of [`each_text_applies_or_is_refused_as_its_row_says`]
/// applies: a part of [`mix`], the text, and its options.
type Apply = fn(&mut Session, Ids) -> (Id, String, GraphApplyOptions);

/// The parts of [`mix`] that the rows name.
#[derive(Clone, Copy)]
struct Ids {
    bass: Id,
    beat: Id,
}

fn plain(part: Id, text: String) -> (Id, String, GraphApplyOptions) {
    (part, text, GraphApplyOptions::default())
}

/// The text of Bass, printed before its output went to Drums.
fn printed_before_a_change(session: &mut Session, bass: Id) -> String {
    let old = session.part_graph_text(bass).expect("a text");
    let drums = edited(&old, &[("#1 -> @\"Master\"", "#1 -> @\"Drums\"")]);
    session.part_graph_apply(bass, &drums, GraphApplyOptions::default()).expect("an apply");
    old
}

fn text_of(session: &mut Session, part: Id) -> String {
    session.part_graph_text(part).expect("a text")
}

/// Each row applies a text to a part of [`mix`]: whether it is applied,
/// whether paw refuses it, whether it is stale, and its message. A refused text changes no
/// byte of the project.
#[test]
fn each_text_applies_or_is_refused_as_its_row_says() {
    type Outcome = (bool, bool, bool);
    let cases: Vec<(&str, Apply, Outcome, &str)> = vec![
        ("a part that is not there", |s, m| plain(m.bass, edited(&text_of(s, m.bass), &[("level=-9dB", "level=-6dB"), ("@\"Master\"", "@\"Drumz\"")])), (false, true, false),
            "line 8: no part or lane \"Drumz\"; nothing changed"),
        ("a cycle in the part", |s, m| plain(m.bass, edited(&text_of(s, m.bass), &[("#1 -> @\"Master\"", "#1 -> @\"Reverb\"\n@\"Reverb\" -> #1")])), (false, true, false),
            "line 9: the wires make a cycle: #1 -> #s1 -> @\"Reverb\" -> #1; nothing changed"),
        ("a head that plays into two parts", |s, m| plain(m.bass, format!("{}#1 -> @\"Drums\"\n", text_of(s, m.bass))), (false, true, false),
            "line 9: the head plays into one part: line 8 gives its output; nothing changed"),
        ("a loop through another part", |s, _| plain(2, edited(&text_of(s, 2), &[("#2 -> @\"Master\"", "#2 -> @\"Bass\"")])), (false, true, false),
            "line 4: Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed"),
        ("a VCA controls a bus", |s, m| plain(m.beat, format!("{}#4 -> @\"Drums#3.gain\"\n", text_of(s, m.beat))), (true, false, false), "Beat: Drums under VCA Beat"),
        ("a bus is no VCA", |s, m| plain(m.bass, edited(&text_of(s, m.bass), &[("@\"Beat\" -> #1.gain", "@\"Drums\" -> #1.gain")])), (false, true, false),
            "line 6: `#1.gain` is a parameter: it takes curve or state, and @\"Drums\" gives audio; nothing changed"),
        ("a VCA over a VCA", |s, m| {
            let role = serde_json::from_value::<NodePatch>(json!({ "role": "vca" })).expect("a patch");
            let other = s.doc.part_add(PartOpts { name: Some("Ride".into()), ..PartOpts::default() }).expect("a part");
            s.doc.node_set(other, role).expect("a VCA");
            s.flush();
            s.checkpoint();
            plain(m.beat, format!("{}#{} -> @\"Ride#{other}.gain\"\n", text_of(s, m.beat), m.beat))
        }, (false, true, false), "line 4: a VCA controls strips and buses, not the VCA Ride; nothing changed"),
        ("a side-chain that makes a loop", |s, m| {
            let compressor = s.device_add(m.bass, "compressor", Default::default()).expect("a compressor");
            plain(m.bass, edited(&text_of(s, m.bass), &[(&format!("compressor #{compressor}"), &format!("compressor #{compressor} key=@\"Reverb\""))]))
        }, (false, true, false), "line 4: a side-chain from Reverb into Bass makes a loop: Bass, Reverb, Bass; nothing changed"),
        ("a lane strip that plays into another part", |s, m| {
            two_audio_lanes(s, m.bass);
            let text = text_of(s, m.bass).replace("\"Room\" -> #1\n", "");
            plain(m.bass, format!("{text}strip #l1\n\"Room\" -> #l1\n#l1 -> @\"Drums\"\n"))
        }, (false, true, false), "line 12: the lane strip `#l1` plays into the head of its part: keep the line `#l1 -> #1`; nothing changed"),
        ("a lane strip that a missing lane feeds", |s, m| {
            two_audio_lanes(s, m.bass);
            let text = text_of(s, m.bass).replace("\"Room\" -> #1\n", "");
            plain(m.bass, format!("{text}\"Room\" -> #1\nstrip #l1\n\"Nobody\" -> #l1\n#l1 -> #1\n"))
        }, (false, true, false), "line 1: Bass has no lane \"Nobody\"; nothing changed"),
        ("a print with no change", |s, m| plain(m.bass, text_of(s, m.bass)), (false, false, false), "Bass: no change"),
        ("a text printed before a change", |s, m| {
            let old = printed_before_a_change(s, m.bass);
            plain(m.bass, edited(&old, &[("#s1 level=-9dB", "#s1 level=-3dB")]))
        }, (false, true, true), "Bass changed since this text was printed: print it again, or apply with force; nothing changed"),
        ("a stale text with force", |s, m| (m.bass, printed_before_a_change(s, m.bass), forced()), (true, false, false), "Bass: output Drums to Master"),
        ("a text with a wrong rev", |s, m| plain(m.bass, edited(&text_of(s, m.bass), &[("rev=", "rev=\"0000\" x=")])), (false, true, true),
            "Bass changed since this text was printed: print it again, or apply with force; nothing changed"),
        ("a hand-written text with no rev", |s, m| {
            let text = text_of(s, m.bass);
            let plain_text = text.lines().enumerate().map(|(row, line)| if row == 0 { "chain 2 \"Bass\"" } else { line }).collect::<Vec<_>>().join("\n") + "\n";
            plain(m.bass, edited(&plain_text, &[("#1 -> @\"Master\"", "#1 -> @\"Drums\"")]))
        }, (true, false, false), "Bass: output Master to Drums"),
    ];
    for (what, apply, (applied_now, refused, stale), message) in cases {
        let Mix { mut session, bass, beat } = mix();
        let (part, text, options) = apply(&mut session, Ids { bass, beat });
        let before = format!("{:?}", session.doc.project);
        let applied = session.part_graph_apply(part, &text, options).expect("an apply");
        assert_eq!(
            (applied.applied, applied.refused, applied.stale, applied.message.as_str()),
            (applied_now, refused, stale, message),
            "{what}:\n{text}"
        );
        if refused {
            assert_eq!(format!("{:?}", session.doc.project), before, "{what}: a refused text changes no byte");
        }
    }
}

#[test]
fn a_dry_run_names_each_move_and_no_band_that_the_text_did_not_touch() {
    let Mix { mut session, bass, .. } = mix();
    let owner = OwnerRef::Part(PartId::new(bass));
    let comp = session.device_add(bass, "compressor", Default::default()).expect("a compressor");
    let gain = session.device_add(bass, "gain", Default::default()).expect("a gain");
    let band = session.doc.chain_wrap(owner, &[NodeId::new(comp)], "band", Default::default()).expect("a band split");
    session.doc.chain_set(owner, band, "values", json!({ "xover": [120, 2000] })).expect("whole crossovers");
    session.flush();
    let text = session.part_graph_text(bass).expect("a text");
    let same = session.part_graph_apply(bass, &text, GraphApplyOptions { dry_run: true, ..forced() }).expect("a dry run");
    assert_eq!(same.changes, Vec::<String>::new(), "the text as printed changes nothing:\n{text}");
    let gain_line = format!("  gain #{gain}");
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|line| line.starts_with("  eq #")).expect("the EQ line");
    let mut reordered: Vec<&str> = lines.iter().copied().filter(|line| *line != gain_line).collect();
    reordered.insert(at, &gain_line);
    let reordered = reordered.join("\n") + "\n";
    let dry = session.part_graph_apply(bass, &reordered, GraphApplyOptions { dry_run: true, ..forced() }).expect("a dry run");
    assert_eq!(dry.changes.len(), 1, "one move:\n{reordered}\n{:?}", dry.changes);
    assert!(dry.changes[0].starts_with(&format!("moved gain #{gain} before eq #")), "{:?}", dry.changes);
}

#[test]
fn a_dry_run_names_the_lane_a_removed_device_takes_and_leaves_the_project_and_the_engine_as_they_were() {
    let Mix { mut session, bass, .. } = mix();
    let eq = session.doc.project.part(bass).expect("Bass").devices()[0].id;
    let lane = session.lane_add(bass, serde_json::from_value(json!({ "target": "param", "device": eq, "param": "b1_freq" })).expect("lane options")).expect("a lane");
    session.lane_set_points(lane, (0..12).map(|beat| (f64::from(beat), 0.5)).collect(), false).expect("points");
    session.flush();
    session.checkpoint();
    let text = session.part_graph_text(bass).expect("a text");
    let without = edited(&text, &[("  eq #5\n", ""), ("\"eq b1_freq\" -> #5.b1_freq\n", "")]);
    let (project, events, edits) = (session.doc.project.clone(), session.doc.events.len(), session.doc.changes());
    let dry = session.part_graph_apply(bass, &without, GraphApplyOptions { dry_run: true, force: true, losses: true }).expect("a dry run");
    assert!(!dry.applied && !dry.refused, "{dry:?}");
    assert_eq!(dry.losses, ["the lane \"eq b1_freq\" (12 points)"], "{dry:?}");
    assert!(std::sync::Arc::ptr_eq(&session.doc.project.parts[0], &project.parts[0]), "the project is as it was");
    assert_eq!((session.doc.events.len(), session.doc.changes(), session.doc.dirty), (events, edits, false), "no event, no edit and no dirty mark");
    assert!(!session.doc.undo.history.step_named(), "no undo label");
    let lint = session.part_graph_apply(bass, &without, GraphApplyOptions { dry_run: true, ..forced() }).expect("a dry run");
    assert_eq!((lint.changes.len(), lint.losses.len()), (dry.changes.len(), 0), "with no `losses` the changes only: {lint:?}");
}

#[test]
fn a_dry_run_that_adds_a_device_and_then_removes_one_names_the_lane_of_the_removed_one() {
    let Mix { mut session, bass, .. } = mix();
    let eq = session.doc.project.part(bass).expect("Bass").devices()[0].id;
    let lane = session.lane_add(bass, serde_json::from_value(json!({ "target": "param", "device": eq, "param": "b1_freq" })).expect("lane options")).expect("a lane");
    session.lane_set_points(lane, (0..12).map(|beat| (f64::from(beat), 0.5)).collect(), false).expect("points");
    session.flush();
    session.checkpoint();
    let devices = session.doc.project.part(bass).expect("Bass").devices().len();
    let ((), words) = session
        .dry_run(|session| {
            session.device_add(bass, "gain", Default::default())?;
            session.doc.device_remove(eq)
        })
        .expect("the add does not end the dry run");
    assert_eq!(words.losses, ["the lane \"eq b1_freq\" (12 points)"], "{words:?}");
    assert_eq!(session.doc.project.part(bass).expect("Bass").devices().len(), devices, "the end puts the devices back");
}
