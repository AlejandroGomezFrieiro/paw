//! The pure functions of a surface: the check, the motions over its boxes,
//! the hit test and the change into cells.

use crate::cells::{BOLD, Cells, Color, Rect, Style};
use crate::surface::{BoxIndex, Lowered, Motion, Only, Surface, SurfaceBox, SurfaceError, SurfaceLink, reveal};
use crate::{Axis, Kind, Node, Plane};

fn card(id: u64, kind: &str, rect: [f32; 4]) -> SurfaceBox {
    SurfaceBox { id, kind: kind.into(), rect, beat: None, row: None, more: Vec::new(), info: None }
}

fn link(from: u64, to: u64, kind: &str) -> SurfaceLink {
    SurfaceLink { from, to, kind: Some(kind.into()) }
}

/// A graph on a page 40 cells wide:
///
/// ```text
///  [1]  [2]  [3]        row of y 0
///  [4]  [5]      [6]    row of y 4 (6 is a label)
///  (2)                  an echo of 2, at y 8
/// ```
///
/// The audio links go 1 to 2 to 3 and 4 to 5, and a master link goes
/// from 5 to 3.
fn graph() -> Surface {
    let mut echo = card(2, "card", [0.0, 8.0, 8.0, 1.0]);
    echo.info = Some("echo".into());
    Surface {
        size: [40.0, 12.0],
        boxes: vec![
            card(1, "card", [0.0, 0.0, 8.0, 2.0]),
            card(2, "card", [10.0, 0.0, 8.0, 2.0]),
            card(3, "card", [20.0, 0.0, 8.0, 2.0]),
            card(4, "card", [0.0, 4.0, 8.0, 2.0]),
            card(5, "card", [10.0, 4.0, 8.0, 2.0]),
            card(6, "label", [24.0, 4.0, 4.0, 1.0]),
            echo,
        ],
        links: vec![link(1, 2, "audio"), link(2, 3, "audio"), link(4, 5, "audio"), link(5, 3, "master")],
        ..Surface::default()
    }
}

/// From, the motion, its count, what it takes, where it goes, and why.
type MotionRow<'a> = (Option<u64>, Motion, Option<u32>, Only<'a>, Option<u64>, &'a str);

#[test]
fn a_motion_goes_to_the_stop_that_its_table_row_names() {
    let surface = graph();
    let index = BoxIndex::new(&surface);
    let any = Only::default();
    let cards = Only { kind: Some("card"), link: None, before: None };
    let audio = Only { kind: None, link: Some("audio"), before: None };
    let labels = Only { kind: Some("label"), link: None, before: None };
    let both = Only { kind: Some("card|label"), link: None, before: None };
    let bare = Only { kind: Some("car"), link: None, before: None };
    let rows: &[MotionRow] = &[
        (Some(1), Motion::Next, None, any, Some(2), "the next stop of the page"),
        (Some(1), Motion::Next, Some(3), any, Some(4), "three stops on"),
        (Some(6), Motion::Next, None, any, None, "the echo of 2 is no stop: 6 is the last"),
        (Some(5), Motion::Next, None, cards, None, "the label is not a card"),
        (Some(6), Motion::Next, None, cards, None, "from a label after the last card: no card on"),
        (Some(4), Motion::Next, None, labels, Some(6), "from a card: the next label"),
        (Some(5), Motion::Next, None, both, Some(6), "a set of kinds takes a label after a card"),
        (Some(6), Motion::Prev, None, both, Some(5), "and a card before a label"),
        (Some(1), Motion::Next, None, bare, None, "a kind is a whole word"),
        (Some(4), Motion::Prev, Some(9), any, Some(1), "back as far as the page goes"),
        (Some(6), Motion::Prev, None, cards, Some(5), "from a label: the card before it"),
        (Some(1), Motion::Prev, None, labels, None, "from a card before each label: no label back"),
        (Some(1), Motion::Prev, None, any, None, "no stop before the first"),
        (Some(1), Motion::Down, None, any, Some(4), "the stop below, in line"),
        (Some(2), Motion::Down, None, any, Some(5), "the stop below 2"),
        (Some(3), Motion::Down, None, any, Some(6), "the label below 3 overlaps it"),
        (Some(3), Motion::Down, None, cards, Some(5), "only cards: the nearest card below"),
        (Some(1), Motion::Down, Some(2), any, Some(4), "nothing below 4: the count stops there"),
        (Some(4), Motion::Down, None, any, None, "no stop below the last row"),
        (Some(5), Motion::Up, None, any, Some(2), "the stop above"),
        (Some(1), Motion::Right, Some(2), any, Some(3), "two stops on the right"),
        (Some(3), Motion::Right, None, any, None, "no stop on the right of 3"),
        (Some(6), Motion::Left, None, any, Some(5), "the stop on the left of the label"),
        (Some(5), Motion::First, None, any, Some(1), "the first stop"),
        (Some(1), Motion::Last, None, any, Some(6), "the last stop"),
        (Some(1), Motion::Last, None, cards, Some(5), "the last card"),
        (Some(1), Motion::First, Some(5), any, Some(5), "the stop number 5"),
        (Some(1), Motion::Last, Some(40), any, Some(6), "a count past the end is the last"),
        (Some(5), Motion::LineStart, None, any, Some(4), "the start of the row"),
        (Some(4), Motion::LineEnd, None, any, Some(6), "the end of the row"),
        (Some(1), Motion::Follow, None, any, Some(2), "along the link"),
        (Some(1), Motion::Follow, Some(2), any, Some(3), "along two links"),
        (Some(5), Motion::Follow, None, audio, None, "only audio: the master link is not one"),
        (Some(5), Motion::Follow, None, any, Some(3), "along the master link"),
        (Some(3), Motion::Back, None, any, Some(2), "back along a link: the nearest row first"),
        (Some(1), Motion::PathEnd, None, audio, Some(3), "along the audio links to the end"),
        (Some(4), Motion::PathEnd, None, audio, Some(5), "the path of 4 ends at 5"),
        (Some(4), Motion::PathEnd, None, any, Some(3), "with the master link, at 3"),
        (Some(3), Motion::PathStart, None, audio, Some(1), "back along the audio links to the start"),
        (Some(6), Motion::PathEnd, None, any, None, "with no link and at the end of its row, it stays"),
        (Some(6), Motion::PathStart, None, any, Some(4), "with no link: the start of the row"),
        (None, Motion::Down, None, any, Some(1), "with no cursor, the first stop"),
        (None, Motion::Last, None, any, Some(6), "with no cursor, the last for Last"),
        (Some(99), Motion::Next, None, any, Some(1), "a cursor on no box starts at the first"),
    ];
    for (from, motion, count, only, want, what) in rows {
        assert_eq!(index.motion(&surface, *from, *motion, *count, *only), *want, "{what}: {from:?} {motion:?} {count:?}");
    }
}

/// A mix: Bass (1) feeds the master (4) and, through the send label 2,
/// the bus Reverb (3). Vocal (5) feeds the master and, through the label
/// 6, Reverb. Reverb and the node 10 feed the master. Node 9 feeds the
/// nodes 7 and 8, one row above and one row below it. The labels have no
/// row, and the rect of the label 6 is far from every row.
fn mix() -> Surface {
    let on_row = |id: u64, kind: &str, x: f32, row: f64| SurfaceBox { row: Some(row), ..card(id, kind, [x, 0.0, 4.0, 1.0]) };
    let links = [(1, 4), (1, 2), (2, 3), (5, 4), (5, 6), (6, 3), (3, 4), (9, 7), (9, 8), (10, 4)];
    Surface {
        size: [40.0, 60.0],
        boxes: vec![
            on_row(1, "card", 0.0, 3.0),
            card(2, "label", [8.0, 3.0, 4.0, 1.0]),
            on_row(3, "card", 16.0, 8.0),
            on_row(4, "sink", 30.0, 4.0),
            on_row(5, "card", 0.0, 7.0),
            card(6, "label", [8.0, 40.0, 4.0, 1.0]),
            on_row(7, "card", 16.0, 2.0),
            on_row(8, "card", 16.0, 4.0),
            on_row(9, "card", 0.0, 3.0),
            on_row(10, "card", 0.0, 4.0),
        ],
        links: links.iter().map(|&(from, to)| link(from, to, "audio")).collect(),
        ..Surface::default()
    }
}

#[test]
fn a_walk_along_the_links_chooses_by_row_and_ends_before_a_kind() {
    let surface = mix();
    let index = BoxIndex::new(&surface);
    let nodes = Only { kind: Some("card|label|sink"), link: Some("audio"), before: Some("sink") };
    let onto_master = Only { before: None, ..nodes };
    let rows: &[MotionRow] = &[
        (Some(1), Motion::PathEnd, None, nodes, None, "the master is the nearest row: the walk ends before it"),
        (Some(1), Motion::PathEnd, None, onto_master, Some(4), "with no kind to end before, it goes onto the master"),
        (Some(5), Motion::PathEnd, None, nodes, Some(3), "a send label has the row of its bus: across it, then before the master"),
        (Some(2), Motion::PathEnd, None, nodes, Some(3), "from a label: to the bus"),
        (Some(3), Motion::PathStart, None, nodes, Some(5), "back across the label of the nearest row: to Vocal, which nothing feeds"),
        (Some(2), Motion::PathStart, None, nodes, Some(1), "back from a label to its source"),
        (Some(3), Motion::PathEnd, None, nodes, None, "the bus feeds only the master: it stays"),
        (Some(10), Motion::PathEnd, None, nodes, None, "a link to the master is no reason to go to the end of the row"),
        (Some(9), Motion::Follow, None, nodes, Some(7), "two ends at the same distance: the first link"),
    ];
    for (from, motion, count, only, want, what) in rows {
        assert_eq!(index.motion(&surface, *from, *motion, *count, *only), *want, "{what}: {from:?} {motion:?}");
    }
}

#[test]
fn a_motion_by_rows_and_to_a_beat_reads_the_rows_and_beats_of_the_boxes() {
    let note = |id: u64, beat: f64, row: f64| SurfaceBox { beat: Some(beat), row: Some(row), ..card(id, "note", [crate::units_of(beat) * 4.0, 0.0, 1.0, 1.0]) };
    let boxes = vec![note(1, 0.0, 2.0), note(2, 1.0, 2.0), note(3, 2.0, 2.0), note(4, 1.0, 5.0), note(5, 1.0, 2.0)];
    let surface = Surface { size: [40.0, 4.0], boxes, ..Surface::default() };
    let index = BoxIndex::new(&surface);
    let any = Only::default();
    let rows: &[(u64, Motion, Option<u64>, &str)] = &[
        (1, Motion::Up, Some(4), "a larger row is up, though the rectangles share a line"),
        (4, Motion::Down, Some(2), "down: the nearest in x of the smaller row"),
        (2, Motion::Down, None, "no row below"),
        (3, Motion::LineStart, Some(1), "the row is the row number"),
        (1, Motion::At(1.5), Some(2), "the last box at or before the beat; of a chord, the first of the page"),
        (3, Motion::At(1.0), Some(2), "a beat on a box: that box"),
        (3, Motion::At(-1.0), Some(1), "before every box: the first of the row"),
        (1, Motion::At(9.0), Some(3), "after every box: the last"),
    ];
    for (from, motion, want, what) in rows {
        assert_eq!(index.motion(&surface, Some(*from), *motion, None, any), *want, "{what}");
    }
}

#[test]
fn a_geometric_motion_reads_touching_boxes_ties_and_boxes_with_no_row() {
    let row = |id: u64, row: f64, rect: [f32; 4]| SurfaceBox { row: Some(row), ..card(id, "x", rect) };
    let boxes = vec![
        card(1, "x", [0.0, 0.0, 2.0, 1.0]),
        card(2, "x", [2.0, 0.0, 2.0, 1.0]),
        card(3, "x", [0.0, 2.0, 1.0, 1.0]),
        card(4, "x", [1.0, 2.0, 1.0, 1.0]),
        row(5, 1.0, [10.0, 0.0, 1.0, 1.0]),
        card(6, "x", [10.0, 3.0, 1.0, 1.0]),
        row(7, -5.0, [10.0, 6.0, 1.0, 1.0]),
    ];
    let surface = Surface { size: [20.0, 8.0], boxes, ..Surface::default() };
    let index = BoxIndex::new(&surface);
    let rows: &[(u64, Motion, Option<u64>, &str)] = &[
        (1, Motion::Right, Some(2), "a box that touches on the right"),
        (2, Motion::Left, Some(1), "a box that touches on the left"),
        (1, Motion::Down, Some(3), "two boxes at one distance: the first of the page"),
        (5, Motion::Down, Some(7), "from a box with a row: only boxes with a row, though 6 is nearer"),
        (6, Motion::Down, Some(7), "from a box with no row: the rectangles"),
    ];
    for (from, motion, want, what) in rows {
        assert_eq!(index.motion(&surface, Some(*from), *motion, None, Only::default()), *want, "{what}");
    }
}

#[test]
fn a_geometric_motion_takes_a_stop_in_its_beam_before_a_nearer_stop_out_of_it() {
    let boxes = vec![
        card(1, "card", [0.0, 0.0, 8.0, 2.0]),
        card(2, "card", [10.0, 2.0, 8.0, 2.0]),
        card(3, "card", [0.0, 5.0, 8.0, 2.0]),
        card(4, "card", [30.0, 0.0, 4.0, 1.0]),
        card(5, "card", [20.0, 2.0, 2.0, 2.0]),
    ];
    let surface = Surface { size: [40.0, 8.0], boxes, ..Surface::default() };
    let index = BoxIndex::new(&surface);
    let rows: &[(u64, Motion, Option<u64>, &str)] = &[
        (1, Motion::Down, Some(3), "the stop below in the column, though 2 is nearer down"),
        (3, Motion::Up, Some(1), "the stop above in the column"),
        (2, Motion::Down, Some(3), "no stop below in its beam: the nearest down"),
        (1, Motion::Right, Some(4), "the stop on the right in the row, though 2 is nearer"),
        (2, Motion::Right, Some(5), "in the beam: the least distance"),
        (4, Motion::Left, Some(1), "the stop on the left in the row"),
    ];
    for (from, motion, want, what) in rows {
        assert_eq!(index.motion(&surface, Some(*from), *motion, None, Only::default()), *want, "{what}");
    }
}

#[test]
fn a_count_round_a_cycle_of_links_goes_by_arithmetic() {
    let boxes = (1..=3u8).map(|id| card(id.into(), "x", [f32::from(id) * 4.0, 0.0, 2.0, 1.0])).collect();
    let surface = Surface { size: [20.0, 2.0], boxes, links: vec![link(1, 2, "a"), link(2, 3, "a"), link(3, 1, "a")], ..Surface::default() };
    let index = BoxIndex::new(&surface);
    let rows: &[(Motion, u32, Option<u64>, &str)] = &[
        (Motion::Follow, 4_000_000_000, Some(2), "four thousand million steps round three stops"),
        (Motion::Follow, 3, None, "once round: back where it started"),
        (Motion::Back, 4, Some(3), "back four steps"),
    ];
    for (motion, count, want, what) in rows {
        assert_eq!(index.motion(&surface, Some(1), *motion, Some(*count), Only::default()), *want, "{what}");
    }
}

#[test]
fn a_hit_finds_the_last_box_drawn_there_its_more_rectangles_and_its_echoes() {
    let mut surface = graph();
    surface.boxes[3].more = vec![[30.0, 10.0, 4.0, 1.0]];
    surface.boxes.push(card(8, "card", [2.0, 0.0, 2.0, 1.0]));
    let index = BoxIndex::new(&surface);
    let rows: &[([f64; 2], Option<u64>, &str)] = &[
        ([11.0, 1.0], Some(2), "inside a card"),
        ([2.5, 0.5], Some(8), "the last box of the page over another"),
        ([5.0, 0.5], Some(1), "the box under it, where the last is not"),
        ([31.0, 10.5], Some(4), "a more rectangle of a box"),
        ([3.0, 8.5], Some(2), "an echo gives the id of its stop"),
        ([8.0, 0.5], None, "the right edge is out of a box"),
        ([39.0, 11.0], None, "no box"),
    ];
    for (at, want, what) in rows {
        assert_eq!(index.hit(&surface, *at), *want, "{what}");
    }
}

#[test]
fn a_hit_and_a_motion_read_the_boxes_of_a_plane_in_its_domain() {
    let plane = Plane { x: Axis { domain: "beat".into(), from: 2.0, per: 4.0 }, y: Axis { domain: "row".into(), from: 0.0, per: 1.0 } };
    let surface = Surface { size: [40.0, 4.0], plane: Some(plane), boxes: vec![card(1, "note", [3.0, 1.0, 0.5, 1.0])], ..Surface::default() };
    let index = BoxIndex::new(&surface);
    assert_eq!(index.rect_of(1), Some([4.0, 1.0, 6.0, 2.0]), "beat 3 is four cells after beat 2, half a beat is two cells");
    assert_eq!(index.hit(&surface, [5.0, 1.5]), Some(1));
}

#[test]
fn a_surface_that_the_kernel_cannot_keep_is_refused_with_the_first_fault() {
    let rows: Vec<(Surface, SurfaceError)> = vec![
        (Surface { size: [f32::NAN, 1.0], ..graph() }, SurfaceError::NotFinite("the size".into())),
        (
            {
                let mut s = graph();
                s.boxes[1].rect[2] = -1.0;
                s
            },
            SurfaceError::NegativeSize("the box 2".into()),
        ),
        (
            {
                let mut s = graph();
                s.boxes[0].more = vec![[f32::INFINITY, 0.0, 1.0, 1.0]];
                s
            },
            SurfaceError::NotFinite("the box 1".into()),
        ),
        (
            {
                let mut s = graph();
                s.boxes[2].beat = Some(f64::NAN);
                s
            },
            SurfaceError::NotFinite("the box 3".into()),
        ),
        (
            {
                let mut s = graph();
                s.links.push(link(4, 77, "audio"));
                s
            },
            SurfaceError::LinkWithoutBox { from: 4, to: 77, missing: 77 },
        ),
        (
            {
                let mut s = graph();
                s.links.push(link(78, 4, "audio"));
                s
            },
            SurfaceError::LinkWithoutBox { from: 78, to: 4, missing: 78 },
        ),
        (
            Surface { nodes: vec![run("a", 0.0, 0.0, "x"), run("a", 0.0, 1.0, "y")], ..Surface::default() },
            SurfaceError::SameKey("a".into()),
        ),
        (Surface { root: vec!["gone".into()], ..Surface::default() }, SurfaceError::RootWithoutNode("gone".into())),
        (
            Surface { nodes: vec![group("g", &["gone"])], ..Surface::default() },
            SurfaceError::KidWithoutNode { node: "g".into(), kid: "gone".into() },
        ),
        (
            Surface { root: vec!["g".into(), "h".into()], nodes: vec![group("g", &["k"]), group("h", &["k"]), run("k", 0.0, 0.0, "x")], ..Surface::default() },
            SurfaceError::SharedNode("k".into()),
        ),
        (Surface { links: vec![link(1, 1, "a"); crate::surface::MAX_LINKS + 1], ..Surface::default() }, SurfaceError::TooManyLinks(262_145)),
        (
            {
                let mut s = graph();
                s.nodes = vec![Node::new("n", Kind::Group, [0.0, 0.0, 1.0, f32::NAN])];
                s
            },
            SurfaceError::NotFinite("the node n".into()),
        ),
        (Surface { boxes: vec![card(1, "x", [0.0; 4]); crate::surface::MAX_BOXES + 1], ..Surface::default() }, SurfaceError::TooManyBoxes(65_537)),
    ];
    for (surface, want) in rows {
        assert_eq!(surface.check(), Err(want.clone()), "{want}");
    }
    assert_eq!(graph().check(), Ok(()), "the graph is good");
    assert_eq!(
        SurfaceError::LinkWithoutBox { from: 4, to: 77, missing: 77 }.to_string(),
        "a link goes from box 4 to box 77, and no box has the id 77"
    );
}

fn group(key: &str, kids: &[&str]) -> Node {
    let mut node = Node::new(key, Kind::Group, [0.0, 0.0, 1.0, 1.0]);
    node.kids = kids.iter().map(|kid| (*kid).to_owned()).collect();
    node
}

fn run(key: &str, x: f32, y: f32, text: &str) -> Node {
    Node::new(key, Kind::Run { text: text.into() }, [x, y, f32::from(u16::try_from(text.chars().count()).expect("a short text")), 1.0])
}

fn lines(cells: &Cells) -> String {
    cells.cells.chunks(cells.width as usize).map(|row| row.iter().map(|c| c.ch).collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// A page of six lines of text under a title bar that does not scroll.
fn page() -> Surface {
    let mut nodes: Vec<Node> = (0..6u8).map(|y| run(&format!("line{y}"), 0.0, f32::from(y), &format!("line {y} of the page"))).collect();
    nodes.push(run("title", 0.0, 0.0, "TITLE"));
    Surface {
        size: [20.0, 6.0],
        root: (0..6).map(|y| format!("line{y}")).collect(),
        pinned: vec!["title".into()],
        nodes,
        viewport: Some([1.0, 1.0, 10.0, 3.0]),
        boxes: vec![card(1, "line", [5.0, 4.0, 1.0, 1.0])],
        ..Surface::default()
    }
}

#[test]
fn a_surface_lowers_to_the_cells_of_its_viewport_at_its_scroll_with_the_pinned_nodes_over_it() {
    let mut lowered = Lowered::new(&page(), [12.0, 4.0]);
    let top = ["TITLE       ", " line 0 of  ", " line 1 of  ", " line 2 of  "];
    assert_eq!(lines(&lowered.cells([0.0, 0.0], Style::default(), &plain)), top.join("\n"), "at the top");
    let scrolled = ["TITLE       ", " 2 of the p ", " 3 of the p ", " 4 of the p "];
    assert_eq!(lines(&lowered.cells([5.0, 2.0], Style::default(), &plain)), scrolled.join("\n"), "five columns on and two rows down");
}

fn plain(_: &str) -> Style {
    Style::default()
}

#[test]
fn a_node_that_names_a_highlight_group_takes_its_style_under_its_own() {
    let red = Some(Color::Indexed(1));
    let blue = Some(Color::Indexed(4));
    let mut warn = run("warn", 0.0, 0.0, "w");
    warn.hl = Some("Warn".into());
    let mut own = run("own", 1.0, 0.0, "o");
    own.hl = Some("Warn".into());
    own.style = Style { fg: blue, on: BOLD, ..Style::default() };
    let surface = Surface { size: [2.0, 1.0], root: vec!["warn".into(), "own".into()], nodes: vec![warn, own], ..Surface::default() };
    let mut lowered = Lowered::new(&surface, [2.0, 1.0]);
    let groups = |group: &str| if group == "Warn" { Style { fg: red, bg: red, ..Style::default() } } else { Style::default() };
    let cells = lowered.cells([0.0, 0.0], Style::default(), &groups);
    let look = |cell: &crate::cells::Cell| (cell.fg, cell.bg, cell.attrs);
    assert_eq!(look(&cells.cells[0]), (Color::Indexed(1), Color::Indexed(1), 0), "the style of the group");
    assert_eq!(look(&cells.cells[1]), (Color::Indexed(4), Color::Indexed(1), BOLD), "its own style over the group");
    let cells = lowered.cells([0.0, 0.0], Style::default(), &plain);
    assert_eq!(look(&cells.cells[0]), (Color::Default, Color::Default, 0), "a new style of the group, at the next draw");
}

#[test]
fn a_box_becomes_the_cells_of_the_window_where_it_shows_and_a_point_of_the_window_a_point_of_the_surface() {
    let lowered = Lowered::new(&page(), [12.0, 4.0]);
    let index = BoxIndex::new(&page());
    let rect = index.rect_of(1).unwrap();
    assert_eq!(lowered.cells_of(rect, [0.0, 2.0]), Rect { x: 6, y: 3, w: 1, h: 1 }, "line 4 shows on the third row of the viewport");
    assert_eq!(lowered.cells_of(rect, [0.0, 0.0]).h, 0, "out of the viewport: no cell");
    assert_eq!(lowered.to_surface([6.5, 3.5], [0.0, 2.0]), Some([5.5, 4.5]));
    assert_eq!(lowered.to_surface([0.5, 3.5], [0.0, 2.0]), None, "the column out of the viewport");
}

/// The box, the scroll before, the scroll after, and why.
type RevealRow = ([f64; 4], [f64; 2], [f64; 2], &'static str);

#[test]
#[expect(clippy::float_cmp, reason = "the test compares places that the code gives without rounding")]
fn a_reveal_scrolls_the_least_that_shows_a_box() {
    let rows: &[RevealRow] = &[
        ([2.0, 1.0, 3.0, 2.0], [0.0, 0.0], [0.0, 0.0], "it shows: no scroll"),
        ([2.0, 5.0, 3.0, 6.0], [0.0, 0.0], [0.0, 3.0], "below: its bottom on the last row"),
        ([2.0, 1.0, 3.0, 2.0], [0.0, 4.0], [0.0, 1.0], "above: its top on the first row"),
        ([12.0, 0.0, 14.0, 1.0], [0.0, 0.0], [4.0, 0.0], "on the right"),
        ([0.0, 0.0, 20.0, 1.0], [5.0, 0.0], [0.0, 0.0], "wider than the viewport: its left"),
    ];
    for (rect, scroll, want, what) in rows {
        assert_eq!(reveal(*rect, [10.0, 3.0], *scroll), *want, "{what}");
    }
}
