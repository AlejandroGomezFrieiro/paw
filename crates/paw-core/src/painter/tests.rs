use std::time::Duration;

use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use serde_json::json;

use super::*;
use crate::clock::ScheduleTime;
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

fn sources(look: &Look) -> Sources<'_> {
    Sources { look, look_revision: 1, master_colour: "#808080", full_colour: false, styles: &|_| Style::default(), known: &|_| true }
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
    let sources = sources(&look);
    let before = painter.drawn;
    for part in parts {
        let row = HeadRow { window: 1, part: *part, height: 3, selected: false, fold: false };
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

/// What a frame shows on the timelines besides the clips.
struct Frame {
    axis: TimeAxis,
    looped: Option<(f64, f64)>,
    scope: Option<(f64, f64)>,
    cursor_clip: Option<Id>,
    chosen: HashMap<Id, Member>,
}

/// Paint the timelines of `parts` in the window `window` as `frame` shows
/// them and give how many the painter drew again.
fn paint_bodies(painter: &mut RowPainter, session: &mut Session, window: WindowId, parts: &[Id], frame: &Frame) -> u64 {
    let look = look();
    let sources = sources(&look);
    let timeline = Timeline {
        axis: frame.axis,
        width: 40,
        lines: &[],
        looped: frame.looped,
        scope: frame.scope,
        cursor_clip: frame.cursor_clip,
        chosen: &frame.chosen,
        recording: false,
        pixels: false,
    };
    let before = painter.bodies_drawn;
    for part in parts {
        let row = BodyRow { window, part: *part, height: 3, selected: false, in_place: false };
        painter.body(row, &timeline, session, &sources).expect("a row that the painter draws");
    }
    painter.bodies_drawn - before
}

/// A change of one thing that a timeline shows.
type Change = Box<dyn Fn(&mut Session, &mut Frame)>;

#[test]
fn a_timeline_is_drawn_again_only_when_what_it_shows_changes() {
    let mut session = session();
    let (bass, keys) = (add(&mut session, "Bass"), add(&mut session, "Keys"));
    let riff = clip(&mut session, bass, json!({ "start": 0, "length": 4, "notes": [{ "pitch": 40, "start": 0, "length": 1 }] }));
    let pad = clip(&mut session, keys, json!({ "start": 8, "length": 4, "notes": [{ "pitch": 60, "start": 0, "length": 2 }] }));
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("riff.midi2");
    session.doc.project.clip_mut(riff).expect("the clip").source = Some(file.clone());
    session.flush();
    let mut painter = RowPainter::default();
    let all = [bass, keys];
    let mut frame = Frame { axis: TimeAxis { left: 0.0, zoom: 2.0 }, looped: None, scope: None, cursor_clip: None, chosen: HashMap::new() };
    let rows: Vec<(&str, Change, u64)> = vec![
        ("the first paint", Box::new(|_, _| {}), 2),
        ("nothing changed, with a clip file that is not there", Box::new(|_, _| {}), 0),
        (
            "a clip of one part",
            Box::new(move |session, _| {
                let patch: ClipPatch = serde_json::from_value(json!({ "name": "low" })).expect("a patch");
                session.clip_patch(riff, patch).expect("the patch");
                session.flush();
            }),
            1,
        ),
        ("the cursor on a clip", Box::new(move |_, frame| frame.cursor_clip = Some(pad)), 1),
        ("the cursor off it", Box::new(|_, frame| frame.cursor_clip = None), 1),
        ("a clip in the set of visual mode", Box::new(move |_, frame| _ = frame.chosen.insert(riff, Member::Member)), 1),
        ("the clip the set started at", Box::new(move |_, frame| _ = frame.chosen.insert(riff, Member::Primary)), 1),
        ("the loop", Box::new(|_, frame| frame.looped = Some((1.0, 3.0))), 2),
        ("the scope", Box::new(|_, frame| frame.scope = Some((0.0, 6.0))), 2),
        (
            "a linked copy of a clip",
            Box::new(move |session, _| {
                session.doc.clip_link(pad).expect("a link");
                session.flush();
            }),
            1,
        ),
        (
            "the order of the parts",
            Box::new(move |session, _| {
                session.doc.part_move(keys, 0).expect("a move");
                session.flush();
            }),
            2,
        ),
        (
            "the clip file comes",
            Box::new(move |session, _| {
                std::fs::write(&file, b"").expect("the file");
                session.set_now(ScheduleTime::from_start(Duration::from_secs(5)));
            }),
            1,
        ),
        ("the left beat", Box::new(|_, frame| frame.axis.left = 1.0), 2),
        ("the zoom", Box::new(|_, frame| frame.axis.zoom = 3.0), 2),
        ("a part", Box::new(move |session, _| patch(session, keys, json!({ "volume": -6 }))), 1),
    ];
    for (what, change, want) in rows {
        change(&mut session, &mut frame);
        assert_eq!(paint_bodies(&mut painter, &mut session, 1, &all, &frame), want, "{what}");
    }
}

#[test]
fn each_window_keeps_its_own_rows() {
    let mut session = session();
    let bass = add(&mut session, "Bass");
    clip(&mut session, bass, json!({ "start": 0, "length": 4, "notes": [{ "pitch": 40, "start": 0, "length": 1 }] }));
    let mut painter = RowPainter::default();
    let frame = |left| Frame { axis: TimeAxis { left, zoom: 2.0 }, looped: None, scope: None, cursor_clip: None, chosen: HashMap::new() };
    let (a, b) = (frame(0.0), frame(8.0));
    let draws = [
        (1, &a, 1, "window A, the first time"),
        (2, &b, 1, "window B at other beats, the first time"),
        (1, &a, 0, "window A again"),
        (2, &b, 0, "window B again"),
    ];
    for (window, frame, want, what) in draws {
        assert_eq!(paint_bodies(&mut painter, &mut session, window, &[bass], frame), want, "{what}");
    }
}
