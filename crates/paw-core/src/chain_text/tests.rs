use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};

use super::*;
use crate::model::Id;
use crate::model::chain::Node;
use crate::model::ids::PartId;

struct Rack {
    session: Session,
    owner: OwnerRef,
    eq: Id,
}

/// A part with an EQ in a rack, and one undo step before any edit.
fn rack() -> Rack {
    let backend = BackendOptions { backend: BackendChoice::Step, ..Default::default() };
    let mut session = Session::new(&backend, Registry::with_builtins()).expect("a session");
    let part = session.doc.part_add(Default::default()).expect("a part");
    let eq = session.device_add(part, "eq", Default::default()).expect("an EQ");
    let owner = OwnerRef::Part(PartId::new(part));
    session.doc.chain_wrap(owner, &[NodeId::new(eq)], "chain", Default::default()).expect("a rack");
    session.flush();
    session.checkpoint();
    Rack { session, owner, eq }
}

fn with_macro(text: &str, eq: Id, link: &str) -> String {
    format!("{}\n  mods\n    macro \"m\" value=40% -> #{eq}.{link}\n", text.trim_end())
}

fn apply(rack: &mut Rack, text: &str) -> ChainApplied {
    let options = ChainApplyOptions { force: true, ..Default::default() };
    rack.session.chain_apply(rack.owner, text, options).expect("an apply")
}

fn depth(rack: &Rack) -> f64 {
    let part = rack.session.doc.project.owner(rack.owner).expect("the part");
    let chain = part.chain().expect("a chain");
    let split = chain.root.branches[0].nodes.iter().find_map(|node| match node {
        Node::Split(split) => Some(split),
        Node::Device(_) => None,
    });
    split.expect("the rack").links[0].depth
}

#[test]
fn a_depth_is_read_in_the_unit_of_its_parameter_and_printed_back_in_it() {
    let cases = [
        ("b1_gain -6dB", "b1_gain -6dB", -6.0 / 48.0),
        ("b1_gain +12dB", "b1_gain +12dB", 0.25),
        ("b1_freq +1998Hz", "b1_freq +1.998kHz", 0.1),
        ("b1_freq -999Hz", "b1_freq -999Hz", -0.05),
        ("b1_gain +25%", "b1_gain +12dB", 0.25),
        ("b1_gain 0.25", "b1_gain +12dB", 0.25),
    ];
    for (written, printed, share) in cases {
        let mut rack = rack();
        let text = with_macro(&rack.session.chain_text(rack.owner).unwrap(), rack.eq, written);
        let applied = apply(&mut rack, &text);
        assert!(applied.applied, "{written}: {}", applied.message);
        assert!((depth(&rack) - share).abs() < 1e-9, "{written}: the share of the range is {}", depth(&rack));
        let text = rack.session.chain_text(rack.owner).unwrap();
        assert!(text.contains(&format!("-> #{}.{printed}\n", rack.eq)), "{written}: the text is\n{text}");
        let again = apply(&mut rack, &text);
        assert!(!again.applied, "{written}: the printed text is the chain: {}", again.message);
    }
}

#[test]
fn an_apply_of_a_depth_in_db_is_one_undo_step() {
    let mut rack = rack();
    let before = rack.session.chain_text(rack.owner).unwrap();
    let text = with_macro(&before, rack.eq, "b1_gain -6dB");
    assert!(apply(&mut rack, &text).applied);
    rack.session.flush();
    rack.session.checkpoint();
    assert!(rack.session.undo(), "an undo step");
    assert_eq!(rack.session.chain_text(rack.owner).unwrap(), before, "one undo takes the macro back");
}

#[test]
fn a_unit_that_the_parameter_does_not_take_changes_nothing_and_says_why() {
    let mut rack = rack();
    let text = with_macro(&rack.session.chain_text(rack.owner).unwrap(), rack.eq, "b1_gain 20Hz");
    let applied = apply(&mut rack, &text);
    assert!(applied.refused && !applied.applied, "{}", applied.message);
    let found: Vec<String> = applied.diagnostics.iter().map(|d| format!("{} {}", d.code, d.message)).collect();
    assert_eq!(found, ["E204 a depth on `b1_gain` is a number in dB or in %, not `20Hz`"]);
}
