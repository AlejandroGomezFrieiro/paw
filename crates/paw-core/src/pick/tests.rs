use super::draw::{DrawArea, Op};
use super::matcher::{self, Mode};
use super::*;

fn lines(texts: &[&str]) -> Vec<PickLine> {
    texts.iter().map(|text| PickLine { text: (*text).into(), ..PickLine::default() }).collect()
}

fn picker(texts: &[&str], ranks: bool, follows: bool) -> Picker {
    let ranker = if ranks { Ranker::Lua } else { Ranker::Kernel };
    let lua_keys = vec!["<C-d>".into(), "x".into()];
    Picker::open(PickOpen { prompt: "> ".into(), ranker, follows, multi: true, lua_keys, lines: lines(texts), ..PickOpen::default() })
}

fn shown(p: &Picker) -> Vec<String> {
    p.matches.iter().map(|m| p.lines[m.index].text.clone()).collect()
}

const WORDS: &[&str] = &["alpha", "beta", "gamma", "delta", "Bass Synth", "bass drum", "Brass", "Synth Pad"];

#[test]
fn the_kernel_leaves_to_lua_the_keys_lua_names_and_the_query_when_lua_ranks() {
    let cases: [(&str, bool, Option<bool>); 8] = [
        ("x", false, None),
        ("<C-d>", false, None),
        ("t", false, Some(false)),
        ("<BS>", false, Some(false)),
        ("<C-n>", false, Some(false)),
        ("t", true, None),
        ("<C-n>", true, Some(false)),
        ("<CR>", false, None),
    ];
    for (key, ranks, read) in cases {
        let mut p = picker(WORDS, ranks, false);
        assert_eq!(p.read(key), read, "{key} with ranks {ranks}");
    }
}

#[test]
fn typing_on_narrows_to_the_lines_that_a_filter_of_all_lines_finds() {
    for query in ["bas", "ba s", "'ass", "b!dr", "synth$", "SYN", "^br"] {
        let mut p = picker(WORDS, false, false);
        for ch in query.chars() {
            p.read(&ch.to_string());
        }
        let all: Vec<matcher::Line> = lines(WORDS).into_iter().map(Into::into).collect();
        let fresh = matcher::filter(query, &all, 0..all.len(), Mode::Fuzzy);
        let expected: Vec<String> = fresh.iter().map(|m| all[m.index].text.clone()).collect();
        assert_eq!(shown(&p), expected, "query {query:?}");
    }
}

#[test]
fn a_read_key_tells_lua_only_when_it_hears_moves_and_the_line_selected_changed() {
    let mut hears = picker(WORDS, false, true);
    assert_eq!(hears.read("<C-n>"), Some(true), "the selection went to beta");
    assert_eq!(hears.read("a"), Some(true), "alpha is first again");
    assert_eq!(hears.read("l"), Some(false), "alpha stays first");
    let mut deaf = picker(WORDS, false, false);
    assert_eq!(deaf.read("<C-n>"), Some(false));
}

#[test]
fn tab_marks_the_line_and_moves_and_ctrl_a_marks_each_match_or_none() {
    let mut p = picker(&["a1", "a2", "b"], false, false);
    p.read("a");
    p.read("<Tab>");
    assert_eq!(p.state().marked, vec![1]);
    assert_eq!(p.state().current, Some(2), "Tab moved down");
    p.read("<C-a>");
    assert_eq!(p.state().marked, vec![1, 2], "each match");
    p.read("<C-a>");
    assert!(p.state().marked.is_empty(), "none when each was marked");
}

#[test]
fn ctrl_w_takes_the_last_word_and_the_spaces_after_it() {
    let mut p = picker(WORDS, false, false);
    p.set(PickSet { query: Some("bass dr  ".into()), ..PickSet::default() });
    p.read("<C-w>");
    assert_eq!(p.state().query, "bass ");
}

fn area(w: i32, h: i32, list_width: i32) -> DrawArea {
    DrawArea {
        x: 0,
        y: 0,
        w,
        h,
        cx: 0,
        cy: 0,
        cw: w,
        ch: h,
        list_width,
        heard: None,
        error: None,
        ellipsis: "…".into(),
        rule: "─".into(),
    }
}

/// The text of each row of the list, as the operations write it.
fn row_texts(ops: &[Op], x: i32) -> Vec<(i32, String)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Text { x: at, y, text, style: None } if *at == x => Some((*y, text.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_list_scrolls_to_the_selection_and_cuts_a_long_line() {
    let texts: Vec<String> = (0..20).map(|i| format!("line {i:02} with a long tail")).collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mut p = picker(&refs, false, false);
    p.marks_column = false;
    p.set(PickSet { selected: Some(12), ..PickSet::default() });
    let ops = p.draw(&area(20, 7, 20));
    let rows = row_texts(&ops, 2);
    assert_eq!(rows.len(), 5, "a list of 5 rows under the query line and the rule");
    assert_eq!(rows.last(), Some(&(6, "line 11 with a l…".to_string())), "the row of the selection is the last, cut");
    let carets: Vec<_> = ops.iter().filter(|op| matches!(op, Op::Text { text, .. } if text == "▶")).collect();
    assert_eq!(carets, [&Op::Text { x: 0, y: 6, text: "▶".into(), style: Some("PickCaret") }]);
}

#[test]
fn the_query_line_says_the_mode_and_the_counts() {
    let mut p = picker(WORDS, false, false);
    p.set(PickSet { mode: Some(Mode::Exact), query: Some("ass".into()), ..PickSet::default() });
    let ops = p.draw(&area(40, 10, 40));
    let count = "exact  3/8";
    assert!(
        ops.contains(&Op::Text { x: 30, y: 0, text: count.into(), style: Some("PickCount") }),
        "{ops:?}"
    );
}
