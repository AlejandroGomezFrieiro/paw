use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use paw_scene::cells::Color;
use serde_json::json;

use super::*;
use crate::model::AutoMode;
use crate::session::{PartOpts, PartPatch};

/// The highlight groups that a head draws with: the test gives each one a
/// color of its own, to read the group of each cell back.
const GROUPS: [&str; 17] = [
    "PartHeader", "PartHeaderSel", "PartName", "PartNameSel", "PartInfo", "PartIndex", "PartRoute", "Mute", "Solo",
    "Armed", "Monitor", "FlagOff", "Input", "Bright", "Automation", "MeterOff", "Hue_fg_e0605a",
];

fn styles(name: &str) -> Style {
    let index = GROUPS.iter().position(|group| *group == name).expect("a group of the head");
    Style { fg: Some(Color::Indexed(u8::try_from(index).expect("few groups"))), ..Style::default() }
}

fn look() -> Look {
    let glyph = |text: &str| text.to_string();
    Look {
        stripe: glyph("▌"),
        stripe_sel: glyph("█"),
        meter_off: glyph("─"),
        chain: glyph("›"),
        out: glyph("→"),
        send: glyph("↗"),
        ellipsis: glyph("…"),
        hues: vec!["#e0605a".into()],
    }
}

fn facts() -> HeadFacts {
    HeadFacts {
        name: "Guitar".into(),
        volume: -3.5,
        pan: -0.3,
        flags: Flags::default(),
        input: Inputs::None,
        automation: AutoMode::Read,
        curves: Curves::None,
        output: None,
        sends: Vec::new(),
        devices: vec!["Synth".into()],
        hue: "Hue_fg_e0605a".into(),
    }
}

/// Each line of `cells` as runs of one group: `{PartName:Guitar }`.
fn runs(cells: &Cells) -> String {
    let mut out = String::new();
    for row in cells.cells.chunks(usize::from(cells.width)) {
        let mut group = None;
        for cell in row {
            let Color::Indexed(index) = cell.fg else { panic!("a cell with no group: {cell:?}") };
            if group != Some(index) {
                if group.is_some() {
                    out.push('}');
                }
                out.push_str(&format!("{{{}:", GROUPS[usize::from(index)]));
                group = Some(index);
            }
            if cell.ch != '\0' {
                out.push(cell.ch);
            }
        }
        out.push_str("}\n");
    }
    out
}

#[test]
fn the_head_of_a_part_draws_the_cells_of_the_golden_rows() {
    let base = facts();
    let cases: [(&str, u16, u16, bool, HeadFacts); 6] = [
        ("default, three rows, selected, muted, input", 20, 3, true, HeadFacts { flags: Flags { mute: true, ..Flags::default() }, input: Inputs::Audio, ..base.clone() }),
        ("wide, one row, automation that plays", 30, 1, false, HeadFacts { curves: Curves::Playing, ..base.clone() }),
        ("narrow, two rows, solo and armed", 12, 2, false, HeadFacts { flags: Flags { solo: true, armed: true, ..Flags::default() }, ..base.clone() }),
        ("too narrow for the chips: the lit flags", 8, 1, false, HeadFacts { flags: Flags { mute: true, solo: true, ..Flags::default() }, ..base.clone() }),
        ("four rows: an output, the devices and a send", 26, 4, false, HeadFacts {
            output: Some("Bus".into()),
            devices: vec!["Synth".into(), "Delay".into()],
            sends: vec![("Reverb".into(), -9.0), ("Echo".into(), -12.25)],
            automation: AutoMode::Touch,
            ..base.clone()
        }),
        ("a name too long, centred pan", 16, 3, false, HeadFacts { name: "A very long name".into(), pan: 0.0, ..base }),
    ];
    let look = look();
    let mut out = String::new();
    for (case, width, height, selected, facts) in cases {
        let paint = HeadPaint { facts: &facts, look: &look, width, height, selected };
        let cells = paint.cells(&styles).unwrap_or_else(|decline| panic!("{case}: {decline}"));
        out.push_str(&format!("# {case}\n{}", runs(&cells)));
    }
    insta::assert_snapshot!(out);
}

#[test]
fn a_head_that_would_name_its_input_is_declined() {
    let facts = HeadFacts { input: Inputs::Midi, ..facts() };
    let paint = HeadPaint { facts: &facts, look: &look(), width: 20, height: 4, selected: false };
    assert_eq!(paint.cells(&styles).err(), Some(Decline::InputLine));
}

fn session() -> Session {
    let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
    let mut session = Session::new(&backend, Registry::with_builtins()).expect("a session");
    session.project_new();
    session
}

fn add(session: &mut Session, name: &str) -> Id {
    let opts = PartOpts { name: Some(name.into()), ..PartOpts::default() };
    let part = session.doc.part_add(opts).expect("a part");
    session.flush();
    part
}

fn patch(session: &mut Session, part: Id, value: serde_json::Value) {
    let patch: PartPatch = serde_json::from_value(value).expect("a patch");
    session.part_patch(part, patch).expect("the patch");
    session.flush();
}

/// Paint the rows of `parts` and give how many the painter drew again.
fn paint(painter: &mut RowPainter, session: &Session, parts: &[Id]) -> u64 {
    let look = look();
    let sources = Sources { session, look: &look, look_revision: 1, styles: &|_| Style::default(), known: &|_| true };
    let before = painter.drawn;
    for part in parts {
        let row = HeadRow { part: *part, height: 3, selected: false };
        painter.head(row, 20, &sources).expect("a row that the painter draws");
    }
    painter.drawn - before
}

#[test]
fn a_row_is_drawn_again_only_when_what_it_shows_changes() {
    let mut session = session();
    let (bass, keys, reverb) = (add(&mut session, "Bass"), add(&mut session, "Keys"), add(&mut session, "Reverb"));
    patch(&mut session, keys, json!({ "sends": [{ "target": reverb, "level": -9 }] }));
    let mut painter = RowPainter::default();
    let all = [bass, keys, reverb];
    assert_eq!(paint(&mut painter, &session, &all), 3, "the first paint");
    assert_eq!(paint(&mut painter, &session, &all), 0, "nothing changed");
    patch(&mut session, bass, json!({ "volume": -6 }));
    assert_eq!(paint(&mut painter, &session, &all), 1, "the volume of one part");
    patch(&mut session, reverb, json!({ "name": "Hall" }));
    assert_eq!(paint(&mut painter, &session, &all), 3, "a name that a send of another part shows");
}
