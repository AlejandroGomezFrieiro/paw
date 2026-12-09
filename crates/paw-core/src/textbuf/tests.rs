use serde_json::json;

use super::edit::{Editor, Insert, Operator, Span, SpanKind, add_number};
use super::motion::{Find, FindHow, Motion, Moving, WordTo};
use super::{Cursor, Line, LineId, Lines, Text};

fn text(rows: &[&str]) -> Text {
    Text::of(rows.iter().map(|row| Line::new(*row)).collect())
}

fn rows(text: &Text) -> Vec<String> {
    text.lines().to_vec().into_iter().map(|line| line.text).collect()
}

fn at(row: usize, col: usize) -> Cursor {
    Cursor { row, col, ..Cursor::default() }
}

const WORD: Motion = Motion::Word { to: WordTo::Next, big: false };
const BACK: Motion = Motion::Word { to: WordTo::Back, big: false };
const END: Motion = Motion::Word { to: WordTo::End, big: false };
const BIG_WORD: Motion = Motion::Word { to: WordTo::Next, big: true };

/// One row of the table of motions: the text, the cursor, the motion, its
/// count, after an operator or not, and where the cursor lands.
struct Moves {
    rows: &'static [&'static str],
    from: (usize, usize),
    motion: Motion,
    count: Option<u32>,
    operator: bool,
    to: (usize, usize),
}

const fn moves(rows: &'static [&'static str], from: (usize, usize), motion: Motion, to: (usize, usize)) -> Moves {
    Moves { rows, from, motion, count: None, operator: false, to }
}

#[test]
fn each_motion_lands_where_vim_lands_at_the_edges_of_the_text() {
    let find = |how, ch| Motion::Find(Find { how, ch });
    let cases = [
        moves(&[""], (1, 0), WORD, (1, 0)),
        moves(&[""], (1, 0), BACK, (1, 0)),
        moves(&[""], (1, 0), END, (1, 0)),
        moves(&[""], (1, 0), Motion::Down, (1, 0)),
        moves(&[""], (1, 0), Motion::LineEnd, (1, 0)),
        moves(&["ab cd"], (1, 0), WORD, (1, 3)),
        moves(&["ab cd"], (1, 3), WORD, (1, 5)),
        moves(&["ab", "cd"], (1, 1), WORD, (2, 0)),
        moves(&["ab", "", "cd"], (1, 0), WORD, (2, 0)),
        moves(&["ab.cd"], (1, 0), WORD, (1, 2)),
        moves(&["ab.cd e"], (1, 0), BIG_WORD, (1, 6)),
        moves(&["ab cd"], (1, 4), BACK, (1, 3)),
        moves(&["ab", "cd"], (2, 0), BACK, (1, 0)),
        moves(&["ab", "", "cd"], (3, 0), BACK, (2, 0)),
        moves(&["ab cd"], (1, 0), END, (1, 1)),
        moves(&["ab cd"], (1, 1), END, (1, 4)),
        moves(&["ab", "cd"], (1, 1), END, (2, 1)),
        moves(&["ñandú 日本 x"], (1, 0), WORD, (1, 6)),
        moves(&["ñandú 日本 x"], (1, 6), END, (1, 7)),
        moves(&["ñandú 日本 x"], (1, 9), BACK, (1, 6)),
        moves(&["日本", "x"], (1, 1), Motion::Down, (2, 0)),
        moves(&["ab cd"], (1, 3), Motion::Left, (1, 2)),
        moves(&["ab cd"], (1, 0), Motion::Left, (1, 0)),
        moves(&["ab cd"], (1, 4), Motion::Right, (1, 4)),
        moves(&["ab cd"], (1, 1), Motion::LineEnd, (1, 4)),
        moves(&["  ab"], (1, 3), Motion::Nonblank, (1, 2)),
        moves(&["    "], (1, 3), Motion::Nonblank, (1, 0)),
        moves(&["ab", "  cd"], (1, 1), Motion::Last, (2, 2)),
        moves(&["  ab", "cd"], (2, 1), Motion::First, (1, 2)),
        moves(&["abcdef"], (1, 4), Motion::Down, (1, 4)),
        moves(&["a,b,c"], (1, 0), find(FindHow::To, ','), (1, 1)),
        moves(&["a,b,c"], (1, 0), find(FindHow::Till, 'c'), (1, 3)),
        moves(&["a,b,c"], (1, 4), find(FindHow::BackTo, 'a'), (1, 0)),
        moves(&["a,b,c"], (1, 4), find(FindHow::BackTill, 'a'), (1, 1)),
        moves(&["a,b,c"], (1, 0), find(FindHow::To, 'z'), (1, 0)),
        moves(&["日本,x"], (1, 0), find(FindHow::To, 'x'), (1, 3)),
        Moves { count: Some(2), ..moves(&["a b c d"], (1, 0), WORD, (1, 4)) },
        Moves { count: Some(9), ..moves(&["a", "b", "c"], (1, 0), Motion::Down, (3, 0)) },
        Moves { count: Some(2), ..moves(&["a", "b", "c"], (3, 0), Motion::First, (2, 0)) },
        Moves { count: Some(2), ..moves(&["a,b,c"], (1, 0), find(FindHow::To, ','), (1, 3)) },
        Moves { operator: true, ..moves(&["ab", "cd"], (1, 0), WORD, (1, 2)) },
        Moves { operator: true, ..moves(&["ab cd"], (1, 3), Motion::LineEnd, (1, 5)) },
        Moves { operator: true, ..moves(&["ab"], (1, 1), Motion::Right, (1, 2)) },
    ];
    for case in cases {
        let text = text(case.rows);
        let mut cursor = at(case.from.0, case.from.1);
        let mut last = None;
        case.motion.run(text.lines(), &mut cursor, Moving { count: case.count, operator: case.operator }, &mut last);
        assert_eq!(cursor.at(), case.to, "{:?} x{:?} from {:?} in {:?}", case.motion, case.count, case.from, case.rows);
    }
}

#[test]
fn a_move_down_keeps_the_column_it_wants_over_a_short_line() {
    let text = text(&["abcdef", "ab", "abcdef"]);
    let mut cursor = at(1, 4);
    cursor.want = Some(4);
    let mut last = None;
    for (motion, to) in [(Motion::Down, (2, 1)), (Motion::Down, (3, 4))] {
        motion.run(text.lines(), &mut cursor, Moving::default(), &mut last);
        assert_eq!(cursor.at(), to);
    }
    Motion::LineEnd.run(text.lines(), &mut cursor, Moving::default(), &mut last);
    Motion::Up.run(text.lines(), &mut cursor, Moving::default(), &mut last);
    assert_eq!(cursor.at(), (2, 1), "after `$` the end of each line");
}

#[test]
fn a_semicolon_finds_the_last_character_again_and_a_comma_the_other_way() {
    let text = text(&["a,b,c,d"]);
    let mut cursor = at(1, 0);
    let mut last = None;
    let till = Motion::Find(Find { how: FindHow::Till, ch: ',' });
    till.run(text.lines(), &mut cursor, Moving::default(), &mut last);
    assert_eq!(cursor.at(), (1, 0), "`t,` stops before the comma next to it");
    for (motion, to) in [(Motion::Again { other_way: false }, (1, 2)), (Motion::Again { other_way: true }, (1, 2))] {
        motion.run(text.lines(), &mut cursor, Moving::default(), &mut last);
        assert_eq!(cursor.at(), to, "{motion:?}");
    }
}

/// The characters that a motion reads on one long line: a word motion
/// reads the characters that it passes, so the count grows with the
/// line and not with its square.
#[test]
fn a_word_motion_on_a_long_line_reads_each_character_it_passes_once() {
    let n = 100_000;
    let rows = ["x".repeat(n) + " y", "a ".repeat(n)];
    let text = Text::of(rows.iter().map(|row| Line::new(row.clone())).collect());
    let lines = text.lines();
    let read = |motion: Motion, from: (usize, usize)| {
        let before = lines.reads();
        let mut cursor = at(from.0, from.1);
        motion.run(lines, &mut cursor, Moving::default(), &mut None);
        (cursor.at(), lines.reads() - before)
    };
    let (to, reads) = read(WORD, (1, 0));
    assert_eq!(to, (1, n + 1));
    assert!(reads <= 2 * n as u64 + 8, "`w` over one long word read {reads} characters");
    let (to, reads) = read(WORD, (2, 2 * n - 4));
    assert_eq!(to, (2, 2 * n - 2));
    assert!(reads <= 8, "`w` near the end of a long line read {reads} characters");
    let (to, reads) = read(BACK, (2, 2 * n - 2));
    assert_eq!(to, (2, 2 * n - 4));
    assert!(reads <= 8, "`b` near the end of a long line read {reads} characters");
    let (to, reads) = read(END, (2, 2 * n - 4));
    assert_eq!(to, (2, 2 * n - 2));
    assert!(reads <= 8, "`e` near the end of a long line read {reads} characters");
}

/// One row of the table of operators: the text, the cursor, the span, the
/// operator, the rows after it, the cursor after it, and the register.
struct Operates {
    rows: &'static [&'static str],
    from: (usize, usize),
    span: Span,
    operator: Operator,
    after: &'static [&'static str],
    to: (usize, usize),
    register: serde_json::Value,
}

const fn char_span(r0: usize, c0: usize, r1: usize, c1: usize) -> Span {
    Span { kind: SpanKind::Char, r0, c0, r1, c1 }
}

const fn line_span(r0: usize, r1: usize) -> Span {
    Span { kind: SpanKind::Line, r0, r1, c0: 0, c1: 0 }
}

const fn block_span(r0: usize, c0: usize, r1: usize, c1: usize) -> Span {
    Span { kind: SpanKind::Block, r0, c0, r1, c1 }
}

#[test]
fn each_operator_changes_its_span_fills_its_register_and_puts_the_cursor_at_its_start() {
    let cases = [
        Operates {
            rows: &["ab cd", "  ef", "gh"],
            from: (1, 1),
            span: line_span(1, 1),
            operator: Operator::Delete,
            after: &["  ef", "gh"],
            to: (1, 2),
            register: json!({ "kind": "lines", "lines": [{ "text": "ab cd" }], "source": "paw://x" }),
        },
        Operates {
            rows: &["only"],
            from: (1, 0),
            span: line_span(1, 1),
            operator: Operator::Delete,
            after: &[""],
            to: (1, 0),
            register: json!({ "kind": "lines", "lines": [{ "text": "only" }], "source": "paw://x" }),
        },
        Operates {
            rows: &["ab", "cd"],
            from: (2, 0),
            span: line_span(2, 2),
            operator: Operator::Delete,
            after: &["ab"],
            to: (1, 0),
            register: json!({ "kind": "lines", "lines": [{ "text": "cd" }], "source": "paw://x" }),
        },
        Operates {
            rows: &["ab cd", "ef"],
            from: (1, 3),
            span: char_span(1, 3, 2, 1),
            operator: Operator::Delete,
            after: &["ab f"],
            to: (1, 3),
            register: json!({ "kind": "text", "text": "cd\ne" }),
        },
        Operates {
            rows: &["日本語x"],
            from: (1, 1),
            span: char_span(1, 1, 1, 3),
            operator: Operator::Delete,
            after: &["日x"],
            to: (1, 1),
            register: json!({ "kind": "text", "text": "本語" }),
        },
        Operates {
            rows: &["abcd", "ef", "ghij"],
            from: (1, 1),
            span: block_span(1, 1, 3, 3),
            operator: Operator::Delete,
            after: &["ad", "e", "gj"],
            to: (1, 1),
            register: json!({ "kind": "block", "rows": ["bc", "f", "hi"] }),
        },
        Operates {
            rows: &["ab cd"],
            from: (1, 3),
            span: char_span(1, 0, 1, 2),
            operator: Operator::Yank,
            after: &["ab cd"],
            to: (1, 0),
            register: json!({ "kind": "text", "text": "ab" }),
        },
        Operates {
            rows: &["Ab cD", "x"],
            from: (1, 0),
            span: line_span(1, 1),
            operator: Operator::Swapcase,
            after: &["aB Cd", "x"],
            to: (1, 0),
            register: serde_json::Value::Null,
        },
        Operates {
            rows: &["ñAb"],
            from: (1, 0),
            span: char_span(1, 0, 1, 3),
            operator: Operator::Lower,
            after: &["ñab"],
            to: (1, 0),
            register: serde_json::Value::Null,
        },
    ];
    for case in cases {
        let mut text = text(case.rows);
        let mut cursor = at(case.from.0, case.from.1);
        let operated = Editor { text: &mut text, cursor: &mut cursor }.operate(case.operator, case.span, "", "paw://x");
        assert_eq!(rows(&text), case.after, "{:?} on {:?} of {:?}", case.operator, case.span, case.rows);
        assert_eq!(cursor.at(), case.to, "the cursor after {:?} on {:?}", case.operator, case.span);
        assert_eq!(operated.register.unwrap_or_default(), case.register, "the register of {:?} on {:?}", case.operator, case.span);
    }
}

#[test]
fn a_change_of_a_word_leaves_the_spaces_after_it_and_stays_open_for_insert_mode() {
    let mut text = text(&["ab   cd"]);
    let mut cursor = at(1, 0);
    let operated = Editor { text: &mut text, cursor: &mut cursor }.operate(Operator::Change, char_span(1, 0, 1, 5), "w", "x");
    assert_eq!(rows(&text), ["   cd"]);
    assert_eq!(operated.insert, Some(None), "insert mode goes on");
    assert!(text.is_open(), "the change stays open for what is typed");
}

#[test]
fn a_yank_of_three_lines_or_more_says_how_many() {
    let mut text = text(&["a", "b", "c"]);
    let mut cursor = at(1, 0);
    let operated = Editor { text: &mut text, cursor: &mut cursor }.operate(Operator::Yank, line_span(1, 3), "", "x");
    assert_eq!(operated.said.map(|said| said.text).as_deref(), Some("3 lines yanked"));
}

#[test]
fn a_text_that_cannot_change_gives_its_message_and_stays() {
    let mut text = text(&["help", "page"]);
    text.set_readonly(Some("help is read only".into()));
    let mut cursor = at(1, 0);
    let mut editor = Editor { text: &mut text, cursor: &mut cursor };
    let said = [
        editor.operate(Operator::Delete, line_span(1, 1), "", "x").said,
        editor.join(2),
        editor.put(Some(&json!({ "kind": "text", "text": "z" })), false, 1, "x"),
        editor.start_insert(Insert::Before),
    ];
    for said in said {
        assert_eq!(said.map(|said| said.text).as_deref(), Some("help is read only"));
    }
    assert_eq!(rows(&text), ["help", "page"]);
}

/// One row of the table of the small changes of normal mode.
struct Small {
    rows: &'static [&'static str],
    from: (usize, usize),
    edit: fn(&mut Editor<'_>) -> Option<crate::keymap::Said>,
    after: &'static [&'static str],
    to: (usize, usize),
}

#[test]
fn each_small_change_of_normal_mode_is_one_undo_step() {
    let cases: [Small; 12] = [
        Small { rows: &["abc"], from: (1, 0), edit: |e| e.replace('x', 2), after: &["xxc"], to: (1, 1) },
        Small { rows: &["abc"], from: (1, 2), edit: |e| e.replace('x', 2), after: &["abc"], to: (1, 2) },
        Small { rows: &["a  ", "  b", "c"], from: (1, 0), edit: |e| e.join(1), after: &["a b", "c"], to: (1, 1) },
        Small { rows: &["a", "b", "c"], from: (1, 0), edit: |e| e.join(3), after: &["a b c"], to: (1, 3) },
        Small { rows: &["", "b"], from: (1, 0), edit: |e| e.join(1), after: &["b"], to: (1, 0) },
        Small { rows: &["aBc"], from: (1, 0), edit: |e| e.tilde(5), after: &["AbC"], to: (1, 2) },
        Small { rows: &["x 9 y"], from: (1, 0), edit: |e| e.increment(1), after: &["x 10 y"], to: (1, 3) },
        Small { rows: &["x -007"], from: (1, 5), edit: |e| e.increment(10), after: &["x 003"], to: (1, 4) },
        Small { rows: &["ab"], from: (1, 0), edit: |e| e.put(Some(&json!({ "kind": "text", "text": "XY" })), false, 2, "x"), after: &["aXYXYb"], to: (1, 4) },
        Small { rows: &["a", "b"], from: (1, 0), edit: |e| e.put(Some(&json!({ "kind": "lines", "lines": [{ "text": " new", "id": 7 }], "source": "paw://x" })), false, 1, "paw://x"), after: &["a", " new", "b"], to: (2, 1) },
        Small { rows: &["ab"], from: (1, 0), edit: |e| e.put(Some(&json!({ "kind": "block", "rows": ["1", "22"] })), false, 1, "x"), after: &["a1 b", " 22"], to: (1, 1) },
        Small { rows: &["ab"], from: (1, 1), edit: |e| e.start_insert(Insert::Below).or_else(|| { e.type_key("z"); e.finish_insert(None); None }), after: &["ab", "z"], to: (2, 0) },
    ];
    for case in cases {
        let mut text = text(case.rows);
        let mut cursor = at(case.from.0, case.from.1);
        let said = (case.edit)(&mut Editor { text: &mut text, cursor: &mut cursor });
        assert_eq!(said, None, "no message for {:?}", case.rows);
        assert_eq!(rows(&text), case.after, "the rows after an edit of {:?}", case.rows);
        assert_eq!(cursor.at(), case.to, "the cursor after an edit of {:?}", case.rows);
        let said = Editor { text: &mut text, cursor: &mut cursor }.undo(false, 1);
        let changed = case.after != case.rows;
        assert_eq!(said.is_none(), changed, "an edit of {:?} that changed is one step to undo", case.rows);
        assert_eq!(rows(&text), case.rows, "one undo takes the edit of {:?} back", case.rows);
    }
}

#[test]
fn a_put_of_rows_keeps_their_ids_only_in_the_buffer_they_came_from() {
    let value = json!({ "kind": "lines", "lines": [{ "text": "p", "id": 3 }, { "text": "q", "id": "a" }], "source": "paw://parts" });
    for (buffer, ids) in [("paw://parts", [Some(LineId::Number(3)), Some(LineId::Name("a".into()))]), ("paw://sends", [None, None])] {
        let mut text = text(&["x"]);
        let mut cursor = at(1, 0);
        Editor { text: &mut text, cursor: &mut cursor }.put(Some(&value), false, 1, buffer);
        let got: Vec<Option<LineId>> = text.lines().to_vec().into_iter().skip(1).map(|line| line.id).collect();
        assert_eq!(got, ids, "the ids put in {buffer}");
    }
}

#[test]
fn a_put_says_why_it_puts_nothing() {
    for (value, said) in [
        (None, "nothing to put yet"),
        (Some(json!({ "kind": "parts", "parts": [] })), "that register holds parts, which is not text"),
        (Some(json!({ "kind": "notes" })), "that register holds notes, which is not text"),
    ] {
        let mut text = text(&["x"]);
        let mut cursor = at(1, 0);
        let got = Editor { text: &mut text, cursor: &mut cursor }.put(value.as_ref(), false, 1, "x");
        assert_eq!(got.map(|said| said.text).as_deref(), Some(said));
    }
}

#[test]
fn undo_and_redo_with_nothing_to_take_say_so() {
    let mut text = text(&["x"]);
    let mut cursor = at(1, 0);
    let mut editor = Editor { text: &mut text, cursor: &mut cursor };
    let undo = editor.undo(false, 1).map(|said| said.text);
    let redo = editor.undo(true, 1).map(|said| said.text);
    assert_eq!(undo.as_deref(), Some("already at the oldest change: the project's own undo is `:undo`"));
    assert_eq!(redo.as_deref(), Some("already at the newest change"));
}

/// A row of the keys of insert mode: the rows before, the cursor, the
/// keys, the rows after and the cursor after.
type Typed = (&'static [&'static str], (usize, usize), &'static [&'static str], &'static [&'static str], (usize, usize));

/// The keys of insert mode, typed one at a time, then `Esc`.
#[test]
fn the_keys_of_insert_mode_edit_at_the_cursor_and_make_one_undo_step() {
    let cases: [Typed; 8] = [
        (&[""], (1, 0), &["h", "日", "<Space>", "<lt>"], &["h日 <"], (1, 3)),
        (&["ab"], (1, 1), &["<CR>"], &["a", "b"], (2, 0)),
        (&["ab", "cd"], (2, 0), &["<BS>"], &["abcd"], (1, 1)),
        (&["ab", "cd"], (1, 2), &["<Del>"], &["abcd"], (1, 1)),
        (&["ab cd"], (1, 5), &["<C-w>"], &["ab "], (1, 2)),
        (&["ab cd"], (1, 4), &["<C-u>", "x"], &["xd"], (1, 0)),
        (&["ab"], (1, 0), &["<End>", "<Tab>"], &["ab  "], (1, 3)),
        (&[""], (1, 0), &["<BS>", "<Del>", "<Left>", "<F5>"], &[""], (1, 0)),
    ];
    for (before, from, keys, after, to) in cases {
        let mut text = text(before);
        let mut cursor = at(from.0, from.1);
        let mut editor = Editor { text: &mut text, cursor: &mut cursor };
        editor.start_insert(Insert::Before);
        for key in keys {
            let typed = editor.type_key(key);
            assert_eq!(typed, *key != "<F5>", "{key} is a key of insert mode");
        }
        editor.finish_insert(None);
        assert_eq!(rows(&text), after, "{keys:?} in {before:?}");
        assert_eq!(cursor.at(), to, "the cursor after {keys:?} in {before:?}");
        Editor { text: &mut text, cursor: &mut cursor }.undo(false, 1);
        assert_eq!(rows(&text), before, "one undo takes {keys:?} back");
    }
}

#[test]
fn typing_many_characters_on_a_long_line_costs_each_character_once() {
    let n = 50_000;
    let mut text = Text::of(vec![Line::new("x".repeat(n))]);
    let mut cursor = at(1, n / 2);
    let mut editor = Editor { text: &mut text, cursor: &mut cursor };
    editor.start_insert(Insert::Before);
    for _ in 0..n {
        editor.type_key("a");
    }
    editor.finish_insert(None);
    assert_eq!(text.lines().len(1), 2 * n);
    assert_eq!(text.lines().reads(), 0, "typing reads no character back");
}

#[test]
fn a_block_insert_types_on_each_row_of_the_block() {
    let mut text = text(&["abc", "d", "efg"]);
    let mut cursor = at(1, 1);
    let mut editor = Editor { text: &mut text, cursor: &mut cursor };
    editor.start_insert(Insert::Before);
    editor.type_key("X");
    let block = super::edit::Block { r0: 1, r1: 3, col: 1, before: "abc".into(), append: false };
    editor.finish_insert(Some(&block));
    assert_eq!(rows(&text), ["aXbc", "dX", "eXfg"]);
}

/// A row of the numbers: the text, the column, what is added, the limit,
/// and the text and the column after.
type Numbered = (&'static str, usize, i64, Option<usize>, Option<(&'static str, usize)>);

#[test]
fn a_number_grows_with_its_sign_its_decimals_and_its_zeros() {
    let cases: [Numbered; 8] = [
        ("vol 9", 0, 1, None, Some(("vol 10", 5))),
        ("vol -1", 0, 2, None, Some(("vol 1", 4))),
        ("pan 0.50", 0, 1, None, Some(("pan 1.50", 7))),
        ("at 007", 0, -8, None, Some(("at -001", 6))),
        ("a1 b2", 2, 1, None, Some(("a1 b3", 4))),
        ("a1 b2", 2, 1, Some(3), None),
        ("none", 0, 1, None, None),
        ("9223372036854775807", 0, 1, None, None),
    ];
    for (text, col, by, limit, want) in cases {
        let got = add_number(text, col, by, limit);
        assert_eq!(got.as_ref().map(|(text, col)| (text.as_str(), *col)), want, "{by} added at {col} of {text:?}");
    }
}

#[test]
fn lines_keep_their_ids_through_a_split_and_a_join() {
    let mut lines = Lines::of(vec![Line { text: "ab".into(), id: Some(LineId::Number(1)) }, Line { text: "cd".into(), id: Some(LineId::Number(2)) }]);
    lines.replace((1, 1), (1, 1), "\n");
    let ids: Vec<Option<LineId>> = lines.to_vec().into_iter().map(|line| line.id).collect();
    assert_eq!(ids, [Some(LineId::Number(1)), None, Some(LineId::Number(2))]);
    lines.replace((1, 1), (3, 0), "");
    assert_eq!(lines.to_vec(), [Line { text: "acd".into(), id: Some(LineId::Number(1)) }]);
}

#[test]
fn an_undo_and_a_redo_give_back_the_ids_of_the_lines() {
    let ids = |text: &Text| -> Vec<Option<LineId>> { text.lines().to_vec().into_iter().map(|line| line.id).collect() };
    let first = vec![Some(LineId::Number(1)), Some(LineId::Number(2)), Some(LineId::Number(3))];
    let mut text = Text::of((1..=3).map(|n| Line { text: format!("l{n}"), id: Some(LineId::Number(n)) }).collect());
    text.begin((1, 0));
    text.edit().delete_rows(2, 2);
    text.finish();
    assert_eq!(ids(&text), [Some(LineId::Number(1)), Some(LineId::Number(3))]);
    text.undo((1, 0));
    assert_eq!(ids(&text), first, "undo gives the deleted line its id");
    text.redo((1, 0));
    assert_eq!(ids(&text), [Some(LineId::Number(1)), Some(LineId::Number(3))], "redo takes it away again");
}

#[test]
fn a_carriage_return_is_a_character_of_its_line_and_does_not_break_it() {
    let lines = Lines::of(vec![Line::new("a\rb"), Line::new("c")]);
    assert_eq!((lines.count(), lines.len(1), lines.line(1)), (2, 3, "a\rb".to_string()));
    assert_eq!(lines.line(2), "c");
}

#[test]
fn an_empty_listing_is_one_line_that_is_not_modified() {
    let text = Text::of(Vec::new());
    assert_eq!(rows(&text), [""]);
    assert!(!text.modified());
    assert_eq!(text.base(), Vec::<Line>::new());
}
