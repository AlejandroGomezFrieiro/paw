use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use serde_json::json;

use super::*;
use crate::session::{ClipOpts, ClipPatch, PartOpts, PartPatch};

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
        bar: glyph("│"),
        beat: glyph("┆"),
        scope_end: glyph("┃"),
        clip_start: glyph("▏"),
        step: glyph("╎"),
        tick: glyph("╵"),
        muted: glyph("⊘ "),
        link: glyph("≡"),
        full: glyph("█"),
        upper: glyph("▀"),
        lower: glyph("▄"),
        peak: glyph("-"),
        eighths: "▁▂▃▄▅▆▇█".chars().map(String::from).collect(),
        hues: vec!["#e0605a".into()],
        ascii: false,
        wave_scale: WaveScale::Linear,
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
    let sources = Sources { look: &look, look_revision: 1, full_colour: false, styles: &|_| Style::default(), known: &|_| true };
    let before = painter.drawn;
    for part in parts {
        let row = HeadRow { part: *part, height: 3, selected: false, fold: false };
        painter.head(row, 20, session, &sources).expect("a row that the painter draws");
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

fn clip(session: &mut Session, part: Id, value: serde_json::Value) -> Id {
    let opts: ClipOpts = serde_json::from_value(value).expect("clip options");
    let clip = session.clip_add(part, opts).expect("a clip");
    session.flush();
    clip
}

/// Paint the timelines of `parts` on `axis` and give how many the painter
/// drew again.
fn paint_bodies(painter: &mut RowPainter, session: &mut Session, parts: &[Id], axis: TimeAxis) -> u64 {
    let look = look();
    let sources = Sources { look: &look, look_revision: 1, full_colour: false, styles: &|_| Style::default(), known: &|_| true };
    let chosen = HashMap::new();
    let timeline =
        Timeline { axis, width: 40, lines: &[], looped: None, scope: None, cursor_clip: None, chosen: &chosen, recording: false, pixels: false };
    let before = painter.bodies_drawn;
    for part in parts {
        let row = BodyRow { part: *part, height: 3, selected: false, in_place: false };
        painter.body(row, &timeline, session, &sources).expect("a row that the painter draws");
    }
    painter.bodies_drawn - before
}

#[test]
fn a_timeline_is_drawn_again_only_when_its_clips_its_part_or_the_time_axis_change() {
    let mut session = session();
    let (bass, keys) = (add(&mut session, "Bass"), add(&mut session, "Keys"));
    let riff = clip(&mut session, bass, json!({ "start": 0, "length": 4, "notes": [{ "pitch": 40, "start": 0, "length": 1 }] }));
    clip(&mut session, keys, json!({ "start": 2, "length": 4, "notes": [{ "pitch": 60, "start": 0, "length": 2 }] }));
    let mut painter = RowPainter::default();
    let all = [bass, keys];
    let axis = TimeAxis { left: 0.0, zoom: 2.0 };
    let rows = [
        ("the first paint", axis, None, 2),
        ("nothing changed", axis, None, 0),
        ("a clip of one part", axis, Some(json!({ "name": "low" })), 1),
        ("the left beat", TimeAxis { left: 1.0, ..axis }, None, 2),
        ("the zoom", TimeAxis { left: 1.0, zoom: 3.0 }, None, 2),
    ];
    for (what, axis, change, want) in rows {
        if let Some(change) = change {
            let patch: ClipPatch = serde_json::from_value(change).expect("a patch");
            session.clip_patch(riff, patch).expect("the patch");
            session.flush();
        }
        assert_eq!(paint_bodies(&mut painter, &mut session, &all, axis), want, "{what}");
    }
    patch(&mut session, keys, json!({ "volume": -6 }));
    assert_eq!(paint_bodies(&mut painter, &mut session, &all, TimeAxis { left: 1.0, zoom: 3.0 }), 1, "a change of one part");
}
