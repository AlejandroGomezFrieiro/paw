use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use serde_json::json;

use super::*;
use crate::session::{PartOpts, PartPatch};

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
    let sources = Sources { session, look: &look, look_revision: 1, full_colour: false, styles: &|_| Style::default(), known: &|_| true };
    let before = painter.drawn;
    for part in parts {
        let row = HeadRow { part: *part, height: 3, selected: false, fold: false };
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
    patch(&mut session, keys, json!({ "solo": true }));
    assert_eq!(paint(&mut painter, &session, &all), 1, "a solo, which only its own row shows");
    patch(&mut session, reverb, json!({ "name": "Hall" }));
    assert_eq!(paint(&mut painter, &session, &all), 3, "a name that a send of another part shows");
}
