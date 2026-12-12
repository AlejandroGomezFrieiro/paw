use std::time::Duration;

use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions, TestInput, TestSignal};
use paw_scene::props::Jump;
use serde_json::json;

use super::*;
use crate::clock::ScheduleTime;
use crate::model::graph::{Body, SendNode};
use crate::rows::{FoldRow, Row, RowKind, RowMap, WindowTime};
use crate::rows::InPlace;
use crate::session::{NestOpts, ClipOpts, ClipPatch, LaneOpts, PartOpts, PartPatch};

pub(super) fn look() -> Look {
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
        notes: glyph("♩"),
        wave: glyph("∿"),
        silent: glyph("∅"),
        play: glyph("▶"),
        overview: glyph("━"),
        send_in: glyph("←"),
        nest: glyph("⧉ "),
        places: glyph("×"),
        nest_guide: '┆',
        nest_close: '┄',
        frame: FrameGlyphs {
            top_left: glyph("╭"),
            top_right: glyph("╮"),
            bottom_left: glyph("╰"),
            bottom_right: glyph("╯"),
            across: glyph("─"),
            down: glyph("│"),
        },
        closed: "▸".into(),
        dot: "·".into(),
        meter_full: '=',
        meter_half: '-',
        playhead: '|',
        cap: 'v',
        eighths: "▁▂▃▄▅▆▇█".chars().map(String::from).collect(),
        hues: vec!["#e0605a".into()],
        ascii: false,
        wave_scale: WaveScale::Linear,
    }
}

static NO_KINDS: std::sync::LazyLock<HashMap<Id, super::KindShown>> = std::sync::LazyLock::new(HashMap::new);

fn sources<'a>(look: &'a Look, routes: &'a Routes, places: &'a Places) -> Sources<'a> {
    Sources { look, look_revision: 1, master_colour: "#808080", full_colour: false, styles: &|_| Style::default(), known: &|_| true, routes, places, kinds: &NO_KINDS }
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
fn paint(painter: &mut RowPainter, session: &Session, parts: &[Id]) -> u64 { paint_kinds(painter, session, parts, &NO_KINDS) }

/// Paint the rows of `parts`, each part of `kinds` with its kind, and give
/// how many the painter drew again.
fn paint_kinds(painter: &mut RowPainter, session: &Session, parts: &[Id], kinds: &HashMap<Id, super::KindShown>) -> u64 {
    let look = look();
    let routes = Routes::of(&session.doc.project);
    let places = Places::default();
    let sources = Sources { kinds, ..sources(&look, &routes, &places) };
    let before = painter.drawn;
    for part in parts {
        let row = HeadRow { window: 1, part: *part, height: 3, selected: false, name: None, place: None };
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
    patch(&mut session, bass, json!({ "input": "1" }));
    assert_eq!(paint(&mut painter, &session, &all), 1, "an input");
    let mut kinds = HashMap::from([(bass, super::KindShown::Letter("K".into()))]);
    assert_eq!(paint_kinds(&mut painter, &session, &all, &kinds), 1, "a kind of part with a letter");
    kinds.insert(bass, super::KindShown::Absent("kit".into()));
    assert_eq!(paint_kinds(&mut painter, &session, &all, &kinds), 1, "the extension of the kind unloaded");
    assert_eq!(paint_kinds(&mut painter, &session, &all, &kinds), 0, "the same kinds");
    let signal = TestSignal::Sine { frequency: 440.0, level: -12.0 };
    let test_input = Some(TestInput { signal, channels: 2 });
    session.engine_restart(&BackendOptions { backend: BackendChoice::Null, test_input, ..Default::default() }).expect("the engine opens a test input");
    assert_eq!(paint(&mut painter, &session, &all), 3, "another input device: the restart of the engine changes each part");
}

fn clip(session: &mut Session, part: Id, value: serde_json::Value) -> Id {
    let opts: ClipOpts = serde_json::from_value(value).expect("clip options");
    let clip = session.clip_add(part, opts).expect("a clip");
    session.flush();
    clip
}

/// What a frame shows on the timelines besides the clips.
struct Frame {
    axis: TimeAxis<'static>,
    lines: Vec<(f64, bool)>,
    looped: Option<(f64, f64)>,
    scope: Option<(f64, f64)>,
    cursor_clip: Option<Id>,
    chosen: HashMap<Id, Member>,
    blocks: Vec<InPlace>,
    letters: HashMap<String, String>,
    lanes_open: bool,
    curve: CurveGlyphs,
    pixels: bool,
}

/// Paint the timelines of `parts` in the window `window` as `frame` shows
/// them and give how many the painter drew again.
fn paint_bodies(painter: &mut RowPainter, session: &mut Session, window: WindowId, parts: &[Id], frame: &Frame) -> u64 {
    let look = look();
    let routes = Routes::of(&session.doc.project);
    let places = Places::default();
    let sources = sources(&look, &routes, &places);
    let timeline = Timeline {
        axis: frame.axis,
        width: 40,
        lines: &frame.lines,
        looped: frame.looped,
        scope: frame.scope,
        cursor_clip: frame.cursor_clip,
        chosen: &frame.chosen,
        recording: false,
        pixels: frame.pixels,
        time: WindowTime::default(),
        curve: frame.curve,
        letters: &frame.letters,
    };
    let before = painter.bodies_drawn;
    for part in parts {
        let blocks: Vec<InPlace> = frame.blocks.iter().filter(|block| block.part == *part).copied().collect();
        let row = BodyRow { window, part: *part, height: 3, selected: false, lanes_open: frame.lanes_open, folded: false, blocks: &blocks };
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
    let mut frame = Frame { axis: TimeAxis::plain(0.0, 2.0), lines: Vec::new(), looped: None, scope: None, cursor_clip: None, chosen: HashMap::new(), blocks: Vec::new(), letters: HashMap::new(), lanes_open: false, curve: CurveGlyphs::Sextant, pixels: false };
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
        ("the bar lines", Box::new(|_, frame| frame.lines = vec![(0.0, true), (1.0, false), (2.0, false)]), 2),
        ("the bar lines of a window that counts from another beat", Box::new(|_, frame| frame.lines = vec![(0.0, false), (1.0, true), (2.0, false)]), 2),
        ("the same bar lines", Box::new(|_, _| {}), 0),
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
        ("the left beat", Box::new(|_, frame| frame.axis = TimeAxis::plain(1.0, 2.0)), 2),
        ("the zoom", Box::new(|_, frame| frame.axis = TimeAxis::plain(1.0, 3.0)), 2),
        ("a time fold closes", Box::new(|_, frame| frame.axis = TimeAxis::new(1.0, 3.0, &[Jump(2.0, 6.0, 1.0)])), 2),
        ("the same fold", Box::new(|_, frame| frame.axis = TimeAxis::new(1.0, 3.0, &[Jump(2.0, 6.0, 1.0)])), 0),
        ("the start of the fold", Box::new(|_, frame| frame.axis = TimeAxis::new(1.0, 3.0, &[Jump(3.0, 6.0, 1.0)])), 2),
        ("the end of the fold", Box::new(|_, frame| frame.axis = TimeAxis::new(1.0, 3.0, &[Jump(3.0, 7.0, 1.0)])), 2),
        ("the width of the fold", Box::new(|_, frame| frame.axis = TimeAxis::new(1.0, 3.0, &[Jump(3.0, 7.0, 2.0)])), 2),
        ("the fold opens", Box::new(|_, frame| frame.axis = TimeAxis::plain(1.0, 3.0)), 2),
        ("a part", Box::new(move |session, _| patch(session, keys, json!({ "volume": -6 }))), 1),
        ("the curve lanes open as rows, which hides the curve", Box::new(|_, frame| frame.lanes_open = true), 2),
        ("the glyphs of the curves", Box::new(|_, frame| frame.curve = CurveGlyphs::Braille), 2),
        ("the terminal shows pixels, on rows that read no file", Box::new(|_, frame| frame.pixels = true), 2),
        ("the same pixels", Box::new(|_, _| {}), 0),
        ("the terminal shows cells again", Box::new(|_, frame| frame.pixels = false), 2),
    ];
    for (what, change, want) in rows {
        change(&mut session, &mut frame);
        assert_eq!(paint_bodies(&mut painter, &mut session, 1, &all, &frame), want, "{what}");
    }
}

#[test]
fn a_subproject_in_a_timeline_is_drawn_again_only_when_what_it_shows_changes() {
    let mut session = session();
    let bridge = session.doc.nest_add(NestOpts { name: Some("Bridge".into()), length: Some(16.0), ..NestOpts::default() }).expect("a subproject");
    let inner = session.doc.part_add(PartOpts { name: Some("Inner".into()), nest: Some(bridge), ..PartOpts::default() }).expect("a part");
    let note = clip(&mut session, inner, json!({ "start": 0, "length": 4, "notes": [{ "pitch": 60, "start": 0, "length": 1 }] }));
    let (host, other) = (add(&mut session, "Song"), add(&mut session, "Other"));
    let block = clip(&mut session, host, json!({ "start": 8, "length": 8, "nest": bridge }));
    let mut painter = RowPainter::default();
    let mut frame = Frame { axis: TimeAxis::plain(0.0, 2.0), lines: Vec::new(), looped: None, scope: None, cursor_clip: None, chosen: HashMap::new(), blocks: Vec::new(), letters: HashMap::new(), lanes_open: false, curve: CurveGlyphs::Sextant, pixels: false };
    frame.blocks.push(InPlace { part: inner, row: host, from: 8.0, to: 16.0, shift: 8.0, clip: block });
    let rows: Vec<(&str, Change, [u64; 2])> = vec![
        ("the first paint", Box::new(|_, _| {}), [1, 1]),
        ("nothing changed", Box::new(|_, _| {}), [0, 0]),
        (
            "a note edited inside the subproject",
            Box::new(move |session, _| {
                let clip = session.doc.project.clip_mut(note).expect("the clip");
                let crate::model::ClipContent::Midi { notes, .. } = &mut clip.content else { panic!("a clip of notes") };
                *notes = notes.map_runs(|run| run.iter().map(|n| crate::model::Note { pitch: n.pitch + 2, ..n.clone() }).collect());
                session.flush();
            }),
            [1, 1],
        ),
        ("a new shift of the block", Box::new(|_, frame| frame.blocks[0].shift = 9.0), [0, 1]),
        ("a new length of the block", Box::new(|_, frame| frame.blocks[0].to = 14.0), [0, 1]),
        (
            "a part more in the subproject",
            Box::new(move |session, _| {
                session.doc.part_add(PartOpts { name: Some("Second".into()), nest: Some(bridge), ..PartOpts::default() }).expect("a part");
                session.flush();
            }),
            [1, 1],
        ),
        ("a part of the subproject changed", Box::new(move |session, _| patch(session, inner, json!({ "volume": -6 }))), [1, 1]),
        (
            "the name of the subproject",
            Box::new(move |session, _| session.doc.nest_set(bridge, "name", json!("Coda")).expect("a name")),
            [1, 0],
        ),
        (
            "a new place of the subproject",
            Box::new(move |session, _| {
                clip(session, other, json!({ "start": 24, "length": 8, "nest": bridge }));
            }),
            [1, 0],
        ),
        (
            "a place that differs by less than a billionth of a beat",
            Box::new(move |session, _| {
                clip(session, other, json!({ "start": 24.000_000_000_1, "length": 8, "nest": bridge }));
            }),
            [0, 0],
        ),
        (
            "a kind that no letter names",
            Box::new(move |session, _| session.doc.nest_set(bridge, "kind", json!("drums")).expect("a kind")),
            [1, 0],
        ),
        ("a letter for the kind", Box::new(|_, frame| _ = frame.letters.insert("drums".into(), "D".into())), [1, 0]),
    ];
    for (what, change, want) in rows {
        change(&mut session, &mut frame);
        let got = [paint_bodies(&mut painter, &mut session, 1, &[host], &frame), paint_bodies(&mut painter, &mut session, 1, &[inner], &frame)];
        assert_eq!(got, want, "{what} (the row of the block, the row of the part in place)");
    }
}

#[test]
fn the_rows_of_two_folders_that_a_file_made_each_the_parent_of_the_other_draw() {
    let mut session = session();
    let (drums, keys) = (add(&mut session, "Drums"), add(&mut session, "Keys"));
    for (part, parent) in [(drums, keys), (keys, drums)] {
        let at = session.doc.project.part_mut(part).expect("the part");
        at.parent = Some(parent);
        at.graph = std::sync::Arc::new(crate::model::graph::PartGraph::default());
    }
    session.flush();
    let frame = Frame { axis: TimeAxis::plain(0.0, 2.0), lines: Vec::new(), looped: None, scope: None, cursor_clip: None, chosen: HashMap::new(), blocks: Vec::new(), letters: HashMap::new(), lanes_open: false, curve: CurveGlyphs::Sextant, pixels: false };
    assert_eq!(paint_bodies(&mut RowPainter::default(), &mut session, 1, &[drums, keys], &frame), 2, "the timelines of both folders");
    assert_eq!(paint(&mut RowPainter::default(), &session, &[drums, keys]), 2, "the heads of both folders");
}

#[test]
fn each_window_keeps_its_own_rows() {
    let mut session = session();
    let bass = add(&mut session, "Bass");
    clip(&mut session, bass, json!({ "start": 0, "length": 4, "notes": [{ "pitch": 40, "start": 0, "length": 1 }] }));
    let mut painter = RowPainter::default();
    let frame = |left| Frame { axis: TimeAxis::plain(left, 2.0), lines: Vec::new(), looped: None, scope: None, cursor_clip: None, chosen: HashMap::new(), blocks: Vec::new(), letters: HashMap::new(), lanes_open: false, curve: CurveGlyphs::Sextant, pixels: false };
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

/// A window of the parts `Bass` and `Keys` and the master, what only the
/// view knows of it, and the heads that Lua draws in it.
struct Shown {
    map: RowMap,
    facts: WindowFacts,
    known: bool,
    bass: Id,
    lua: Vec<LuaHeadAsk>,
}

/// What a frame asks of the head that Lua draws on the row of `part`, of
/// 20 columns and 3 lines at the top of the screen, all shown.
fn lua_ask(part: Id, key: &str) -> LuaHeadAsk {
    let at = paw_scene::cells::Rect { x: 0, y: 0, w: 20, h: 3 };
    LuaHeadAsk { row: LuaRow { part, lane: None }, key: key.into(), width: 20, height: 3, at, shown: at }
}

/// Why the painter declines the window `shown`, if it does.
fn declined(session: &mut Session, shown: &Shown) -> Option<Decline> {
    if let Some(decline) = window_decline(&shown.map, &session.doc.project, shown.facts) {
        return Some(decline);
    }
    let look = look();
    let known = |_: &str| shown.known;
    let routes = Routes::of(&session.doc.project);
    let places = Places::default();
    let sources = Sources { known: &known, ..sources(&look, &routes, &places) };
    let mut painter = RowPainter::default();
    painter.lua.tell(1, shown.lua.clone());
    paint_shown(&mut painter, session, &sources, &shown.map, None).err()
}

/// Paint the rows of `map` in window 1, 20 columns of heads and 3 lines a
/// row, with the cursor on `cursor`.
fn paint_shown(painter: &mut RowPainter, session: &mut Session, sources: &Sources, map: &RowMap, cursor: Option<Id>) -> Result<Vec<PaintedRow>, Decline> {
    let chosen = HashMap::new();
    let timeline = Timeline {
        axis: TimeAxis::plain(0.0, 2.0),
        width: 40,
        lines: &[],
        looped: None,
        scope: None,
        cursor_clip: None,
        chosen: &chosen,
        recording: false,
        pixels: false,
        time: WindowTime::default(),
        curve: CurveGlyphs::Sextant,
        letters: &HashMap::new(),
    };
    let rows: Vec<PlacedRow> = map.parts.iter().zip(0..).map(|(&part, i)| PlacedRow { part, line: Line::Row(RowKind::Part), y: i * 3, h: 3 }).collect();
    let master = map.master.map(|part| PlacedRow { part, line: Line::Row(RowKind::Part), y: 6, h: 3 });
    let paint = WindowPaint { window: 1, rows: &rows, master, head_width: 20, cursor_part: cursor, cursor_row: RowKind::Part, cursor_beat: 0.0, open_lanes: &[], names: &HashMap::new(), folded: &[], places: &[], place: None };
    painter.window(&paint, &timeline, session, sources)
}

/// The first character of the head of each row of `painted`.
fn first_glyphs(painted: &[PaintedRow]) -> Vec<char> {
    painted.iter().map(|row| row.head.cells.cells[0].ch).collect()
}

#[test]
fn a_head_that_lua_draws_shows_the_cells_that_lua_drew_for_the_state_of_its_row() {
    let mut session = session();
    let (bass, keys) = (add(&mut session, "Bass"), add(&mut session, "Keys"));
    let map = RowMap { rows: vec![Row { part: bass, kind: RowKind::Part }, Row { part: keys, kind: RowKind::Part }], parts: vec![bass, keys], ..RowMap::default() };
    let look = look();
    let routes = Routes::of(&session.doc.project);
    let places = Places::default();
    let sources = sources(&look, &routes, &places);
    let mut painter = RowPainter::default();
    let drawn = |glyph: char| {
        let mut cells = paw_scene::cells::Cells::new(20, 3);
        cells.cells[0].ch = glyph;
        cells
    };
    painter.lua.tell(1, vec![lua_ask(bass, "a")]);
    let meter = Some(paw_scene::cells::Rect { x: 2, y: 1, w: 8, h: 1 });
    painter.lua.keep(1, LuaRow { part: bass, lane: None }, false, drawn('n'), LuaDrawn { meter, name_at: Some(3), ..LuaDrawn::default() });
    painter.lua.keep(1, LuaRow { part: bass, lane: None }, true, drawn('s'), LuaDrawn::default());
    let elsewhere = paint_shown(&mut painter, &mut session, &sources, &map, None).expect("the window");
    assert_eq!(first_glyphs(&elsewhere), ['n', '▌'], "the cursor on no row: Bass shows what Lua drew for a row that is not selected, Keys the head of paw");
    assert_eq!((elsewhere[0].head.meter, elsewhere[0].head.name_at), (meter, Some(3)), "the meter and the column of the marks that Lua gave");
    let on_bass = paint_shown(&mut painter, &mut session, &sources, &map, Some(bass)).expect("the window");
    assert_eq!(first_glyphs(&on_bass), ['s', '▌'], "the cursor on Bass: what Lua drew for a selected row");
}

/// A change of the window that makes the painter decline it.
type Shows = fn(&mut Session, &mut Shown);

#[test]
fn the_painter_declines_a_window_by_the_first_row_that_it_cannot_draw() {
    let cases: [(&str, Shows, Decline); 7] = [
        ("a layer of an extension", |_, shown| shown.facts.layers = true, Decline::Layers),
        (
            "a closed fold of parts in a part column without its folds",
            |_, shown| {
                shown.map.fold_rows.push(FoldRow { part: shown.bass, fold: 1 });
                shown.facts.bare_names = true;
            },
            Decline::BareNames,
        ),
        ("a head that Lua draws with no cells kept", |_, shown| shown.lua.push(lua_ask(shown.bass, "a")), Decline::Head),
        (
            "a part whose head is a send",
            |session, shown| {
                let part = session.doc.project.part_mut(shown.bass).expect("the part");
                part.head_mut().expect("the head").body = Body::Send(SendNode { level_db: 0.0, pre: false });
            },
            Decline::OtherHead,
        ),
        ("a color with no highlight group", |_, shown| shown.known = false, Decline::NoHue),
        (
            "a clip with a modifier of a kind of an extension",
            |session, shown| {
                clip(session, shown.bass, json!({ "start": 0, "length": 2, "modifiers": [{ "kind": "echo.ext", "params": {} }] }));
            },
            Decline::Modifiers,
        ),
        (
            "a volume curve on the master",
            |session, shown| {
                let master = shown.map.master.expect("the master");
                let opts: LaneOpts = serde_json::from_value(json!({ "target": "volume", "points": [[0, -6]] })).expect("lane options");
                session.lane_add(master, opts).expect("a lane");
                session.flush();
            },
            Decline::MasterCurve,
        ),
    ];
    for first in 0..=cases.len() {
        let mut session = session();
        let (bass, keys) = (add(&mut session, "Bass"), add(&mut session, "Keys"));
        let map = RowMap {
            rows: vec![Row { part: bass, kind: RowKind::Part }, Row { part: keys, kind: RowKind::Part }],
            parts: vec![bass, keys],
            master: Some(session.doc.project.master.id()),
            ..RowMap::default()
        };
        let mut shown = Shown { map, facts: WindowFacts::default(), known: true, bass, lua: Vec::new() };
        for (_, shows, _) in &cases[first..] {
            shows(&mut session, &mut shown);
        }
        let (what, want) = cases.get(first).map_or(("nothing that the painter does not draw", None), |(what, _, want)| (*what, Some(*want)));
        assert_eq!(declined(&mut session, &shown), want, "{what}, and each row after it");
    }
}

/// The options of a lane of `part`, from its send node `send` and its
/// device `gain`.
type LaneOf = fn(send: Id, gain: Id) -> serde_json::Value;

#[test]
fn a_curve_lane_shows_the_name_the_value_and_the_range_of_its_target_or_declines_a_target_that_only_lua_names() {
    let shows = |name: &str, value: &str, range: (f64, f64)| Ok(rows::LaneFacts { name: name.into(), value: value.into(), range });
    let cases: [(&str, LaneOf, Result<rows::LaneFacts, Decline>); 7] = [
        ("a volume lane with no points", |_, _| json!({ "target": "volume" }), shows("Volume", "-4.5 dB", (-60.0, 6.0))),
        ("a pan lane with no points", |_, _| json!({ "target": "pan" }), shows("Pan", "L25", (-1.0, 1.0))),
        ("a send level lane with no points", |send, _| json!({ "target": "send", "node": send, "name": "To FX" }), shows("To FX", "-9.0 dB", (-120.0, 24.0))),
        ("a send level lane with a point", |send, _| json!({ "target": "send", "node": send, "name": "To FX", "points": [[0, -30]] }), shows("To FX", "-30.0 dB", (-120.0, 24.0))),
        ("the mute of a send", |send, _| json!({ "to": { "node": send, "param": "mute" } }), Err(Decline::LaneTarget)),
        ("a parameter", |_, gain| json!({ "target": "param", "device": gain, "param": "gain" }), Err(Decline::LaneTarget)),
        ("the states of a device", |_, gain| json!({ "target": "state", "device": gain }), Err(Decline::LaneTarget)),
    ];
    for (what, options, want) in cases {
        let mut session = session();
        let (part, fx) = (add(&mut session, "Keys"), add(&mut session, "FX"));
        patch(&mut session, part, json!({ "volume": -4.5, "pan": -0.25, "sends": [{ "target": fx, "level": -9 }] }));
        let gain = session.device_add(part, "gain", crate::session::DeviceOpts::default()).expect("a gain");
        let send = session.doc.project.part(part).and_then(|p| p.send_nodes().next()).map(|(id, _)| id.get()).expect("a send node");
        let opts: LaneOpts = serde_json::from_value(options(send, gain)).expect("lane options");
        let lane = session.lane_add(part, opts).expect("a lane");
        session.flush();
        let keys = session.doc.project.part(part).expect("Keys");
        let curve = keys.curve_lane(lane).expect("the lane");
        assert_eq!(rows::lane_facts(keys, curve, 2.0), want, "{what}");
    }
}
