use super::*;

const WINDOW: WindowId = 1;
const ROW: LuaRow = LuaRow { part: 7, lane: None };

/// What a frame asks of the head of `ROW`: 20 columns and 3 lines, with
/// the key `key`, the lines from `first` to `last` of it shown.
fn ask(key: &str, width: u16, first: i32, last: i32) -> LuaHeadAsk {
    let at = Rect { x: 4, y: 10, w: i32::from(width), h: 3 };
    LuaHeadAsk { row: ROW, key: key.into(), width, height: 3, at, shown: Rect { x: 0, y: first, w: i32::from(width), h: last - first + 1 } }
}

/// What Lua does after a frame asked: draws a state of the head.
#[derive(Clone, Copy)]
enum Draw {
    State(bool),
    Pictured,
}

/// Ask `first`, draw `draws`, then ask `then`: gives whether the second
/// ask finds cells missing.
fn missing_after(first: LuaHeadAsk, draws: &[Draw], then: LuaHeadAsk) -> bool {
    let mut heads = LuaHeads::default();
    heads.tell(WINDOW, vec![first]);
    for draw in draws {
        let (selected, pictured) = match *draw {
            Draw::State(selected) => (selected, false),
            Draw::Pictured => (false, true),
        };
        assert!(heads.keep(WINDOW, ROW, selected, Cells::new(20, 3), LuaDrawn { pictured, ..LuaDrawn::default() }), "the asked head keeps");
    }
    heads.tell(WINDOW, vec![then]) == [0]
}

#[test]
fn a_frame_asks_lua_for_the_cells_of_a_head_until_both_states_are_kept_for_its_key_size_and_shown_cells() {
    let both = [Draw::State(false), Draw::State(true)];
    let cases: [(&str, LuaHeadAsk, &[Draw], LuaHeadAsk, bool); 9] = [
        ("nothing drawn", ask("a", 20, 0, 2), &[], ask("a", 20, 0, 2), true),
        ("one state drawn", ask("a", 20, 0, 2), &both[..1], ask("a", 20, 0, 2), true),
        ("the other state drawn", ask("a", 20, 0, 2), &both[1..], ask("a", 20, 0, 2), true),
        ("both drawn, the same ask", ask("a", 20, 0, 2), &both, ask("a", 20, 0, 2), false),
        ("both drawn, a new key", ask("a", 20, 0, 2), &both, ask("b", 20, 0, 2), true),
        ("both drawn, a new width", ask("a", 20, 0, 2), &both, ask("a", 21, 0, 2), true),
        ("both drawn with one line shown, then all", ask("a", 20, 2, 2), &both, ask("a", 20, 0, 2), true),
        ("both drawn, then fewer lines shown", ask("a", 20, 0, 2), &both, ask("a", 20, 1, 2), false),
        ("a head with pixels", ask("a", 20, 0, 2), &[Draw::Pictured], ask("a", 20, 0, 2), false),
    ];
    for (what, first, draws, then, want) in cases {
        assert_eq!(missing_after(first, draws, then), want, "{what}");
    }
}

/// The cells that the painter takes for `ROW` of 20 by 3, selected or
/// not, as the result's variant: `Some(Ok)` gives the first character.
fn cells_of(heads: &LuaHeads, width: u16, selected: bool) -> Option<Result<char, Decline>> {
    heads.cells(WINDOW, ROW, width, 3, selected).map(|got| got.map(|head| head.cells.cells[0].ch))
}

#[test]
fn the_painter_takes_the_kept_cells_of_the_state_and_declines_a_head_whose_cells_it_does_not_keep() {
    let kept = |glyph: char| {
        let mut cells = Cells::new(20, 3);
        cells.cells[0].ch = glyph;
        cells
    };
    let mut heads = LuaHeads::default();
    assert_eq!(cells_of(&heads, 20, false), None, "a row that no frame asked: a head of paw");
    heads.tell(WINDOW, vec![ask("a", 20, 0, 2)]);
    assert_eq!(cells_of(&heads, 20, false), Some(Err(Decline::Head)), "asked, nothing drawn");
    heads.keep(WINDOW, ROW, true, kept('s'), LuaDrawn::default());
    assert_eq!((cells_of(&heads, 20, false), cells_of(&heads, 20, true)), (Some(Err(Decline::Head)), Some(Ok('s'))), "only the selected state drawn");
    heads.keep(WINDOW, ROW, false, kept('n'), LuaDrawn::default());
    assert_eq!(cells_of(&heads, 20, false), Some(Ok('n')), "the state that is not selected");
    assert_eq!(cells_of(&heads, 24, false), Some(Err(Decline::Head)), "a row of another width");
    heads.forget();
    assert_eq!(cells_of(&heads, 20, true), Some(Err(Decline::Head)), "a highlight group changed: still a head of Lua, with no cells");
    heads.tell(WINDOW, vec![ask("a", 20, 0, 2)]);
    heads.keep(WINDOW, ROW, false, Cells::new(20, 3), LuaDrawn { pictured: true, ..LuaDrawn::default() });
    assert_eq!(cells_of(&heads, 20, true), Some(Err(Decline::HeadPicture)), "a head that shows pixels");
    heads.tell(WINDOW, Vec::new());
    assert_eq!(cells_of(&heads, 20, false), None, "the next frame asks no head there");
    assert!(!heads.keep(WINDOW, ROW, false, kept('n'), LuaDrawn::default()), "cells of a head that the frame did not ask are not kept");
    heads.tell(WINDOW, vec![ask("a", 20, 0, 2)]);
    heads.forget_window(WINDOW);
    assert_eq!(cells_of(&heads, 20, false), None, "the window closed");
}

#[test]
fn a_window_reads_moving_while_a_kept_head_read_the_cursor_or_a_level_when_it_drew() {
    let mut heads = LuaHeads::default();
    assert!(!heads.reads_moving(WINDOW), "no head");
    heads.tell(WINDOW, vec![ask("a", 20, 0, 2)]);
    heads.keep(WINDOW, ROW, false, Cells::new(20, 3), LuaDrawn::default());
    assert!(!heads.reads_moving(WINDOW), "a head that read neither");
    heads.keep(WINDOW, ROW, true, Cells::new(20, 3), LuaDrawn { moving: true, ..LuaDrawn::default() });
    assert!(heads.reads_moving(WINDOW), "one state read the cursor");
    heads.tell(WINDOW, vec![ask("a", 20, 0, 2)]);
    assert!(heads.reads_moving(WINDOW), "the same key keeps the cells and what they read");
    heads.tell(WINDOW, vec![ask("b", 20, 0, 2)]);
    assert!(!heads.reads_moving(WINDOW), "a new key: the cells are not kept");
}
