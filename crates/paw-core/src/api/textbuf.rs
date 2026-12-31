//! `paw.api`: the text of each text buffer and the cursor of each window
//! that shows one (`crate::textbuf`). runtime/lua/paw/textbuf.tl reads and
//! edits its lines here, and runs the motions and the edits of its keys by
//! name. The kernel runs the same motions and edits for a key with no call
//! into Lua (`run_motion`, `edit`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Shared;
use super::typed::{Data, Many};
use crate::events::{KernelEvent, TextbufChanged};
use crate::keymap::{Change, Done, Native, Repeat, Said, Typing};
use crate::textbuf::edit::{Block, Editor, add_number, Insert, Operator, Span, SpanKind, TextKey};
use crate::textbuf::motion::{Find, FindHow, Motion, Moving, word_object};
use crate::textbuf::{BufferId, Cursor, Line, Text};
use crate::view_state::WindowId;

fn no_text(buffer: BufferId) -> mlua::Error {
    mlua::Error::runtime(format!("buffer {buffer} has no text"))
}

/// Run `read` on the text of `buffer`.
fn with_text<R>(sh: &Shared, buffer: BufferId, read: impl FnOnce(&Text) -> R) -> mlua::Result<R> {
    sh.texts.borrow().get(buffer).map(read).ok_or_else(|| no_text(buffer))
}

/// Run `change` on the text of `buffer`.
fn with_text_mut<R>(sh: &Shared, buffer: BufferId, change: impl FnOnce(&mut Text) -> R) -> mlua::Result<R> {
    sh.texts.borrow_mut().get_mut(buffer).map(change).ok_or_else(|| no_text(buffer))
}

/// What Lua reads of a text at each frame.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct TextState {
    /// How many lines: 1 at least.
    pub count: usize,
    /// Goes up at each change, undo, redo and read.
    pub tick: u64,
    /// The lines differ from the lines that the kind read.
    pub modified: bool,
    /// A change is open: insert mode, or an edit of Lua that has not ended.
    pub open: bool,
    /// How many changes `u` can take back.
    pub undos: usize,
    /// How many changes `Ctrl-r` can make again.
    pub redos: usize,
}

/// An edit of a text buffer at the cursor of a window, as a key runs it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(rename = "TextEdit")]
pub(crate) enum TextEdit {
    /// `r`: `count` characters as `char`.
    Replace { char: String, count: usize },
    /// `r` in visual mode: each character of `span` as `char`.
    ReplaceSpan { span: Span, char: String },
    /// `J`.
    Join { count: usize },
    /// `~`.
    Tilde { count: usize },
    /// `Ctrl-a`, `Ctrl-x`: add `by` to the number at or after the cursor.
    Increment { by: i64 },
    /// `Ctrl-a`, `Ctrl-x` in visual mode: add `by` to the numbers of `span`.
    IncrementSpan { span: Span, by: i64 },
    /// `p`, `P`: put the register `register` (the unnamed one if none).
    Put {
        before: bool,
        #[serde(default)]
        register: Option<String>,
        count: usize,
    },
    /// `u`, `Ctrl-r`.
    Undo { redo: bool, count: usize },
    /// `i`, `a`, `I`, `A`, `o`, `O`: open insert mode.
    Insert { how: Insert },
    /// A key typed in insert mode.
    Type { key: String },
    /// Text pasted in insert mode.
    Paste { text: String },
    /// Leave insert mode, with the block of a block insert.
    FinishInsert {
        #[serde(default)]
        block: Option<Block>,
    },
}

/// What an edit or an operator did: the message, whether a key of
/// insert mode was taken, and the insert that `c` opens.
#[derive(Debug, Default, Serialize, JsonSchema)]
#[schemars(rename = "TextEdited")]
pub(crate) struct Edited {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<Said>,
    /// A key of insert mode that is not an edit (`Esc`, `<C-o>`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_typed: bool,
    /// `c` goes on in insert mode.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub insert: bool,
    /// The block of a `c` on a block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<Block>,
}

/// The columns of a word on the row of the cursor: from `c0` up to `c1`,
/// the end left out.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "TextWord")]
pub(crate) struct Word {
    pub c0: usize,
    pub c1: usize,
}

/// A text with a number changed, and the column of the last character of
/// the number.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "TextNumbered")]
pub(crate) struct Numbered {
    pub text: String,
    pub col: usize,
}

/// The one character of a key, if it is one character.
fn key_char(key: &str) -> Option<char> {
    let mut chars = key.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// Run `edit` on the text of `buffer` at the cursor of `window`. The
/// register of a put is read in the registers of the seat whose turn it is.
fn run_edit(sh: &Shared, buffer: BufferId, window: WindowId, edit: TextEdit) -> mlua::Result<Edited> {
    let register = match &edit {
        TextEdit::Put { register, .. } => {
            let seat = sh.view_state.borrow().seat();
            sh.keymap.borrow_mut().seats.registers(seat).get(register.as_deref()).cloned()
        }
        _ => None,
    };
    let mut texts = sh.texts.borrow_mut();
    let Some((text, cursor)) = texts.both(buffer, window) else { return Err(no_text(buffer)) };
    let source = text.name().to_owned();
    let mut editor = Editor { text, cursor };
    let mut edited = Edited::default();
    edited.said = match edit {
        TextEdit::Replace { char, count } => key_char(&char).and_then(|ch| editor.replace(ch, count.max(1))),
        TextEdit::ReplaceSpan { span, char } => key_char(&char).and_then(|ch| editor.replace_span(span, ch)),
        TextEdit::Join { count } => editor.join(count),
        TextEdit::Tilde { count } => editor.tilde(count.max(1)),
        TextEdit::Increment { by } => editor.increment(by),
        TextEdit::IncrementSpan { span, by } => editor.increment_span(span, by),
        TextEdit::Put { before, count, .. } => editor.put(register.as_ref(), before, count.max(1), &source),
        TextEdit::Undo { redo, count } => editor.undo(redo, count),
        TextEdit::Insert { how } => editor.start_insert(how),
        TextEdit::Type { key } => {
            edited.not_typed = !editor.type_key(&key);
            None
        }
        TextEdit::Paste { text } => {
            editor.paste(&text);
            None
        }
        TextEdit::FinishInsert { block } => {
            editor.finish_insert(block.as_ref());
            None
        }
    };
    Ok(edited)
}

/// Run `operator` on `span` of the text of `buffer` at the cursor of
/// `window`, and fill the register `register` of the seat whose turn it
/// is. `keys` are the keys of the motion.
fn run_operator(sh: &Shared, buffer: BufferId, window: WindowId, operator: Operator, span: Span, keys: &str, register: Option<&str>) -> mlua::Result<Edited> {
    let operated = {
        let mut texts = sh.texts.borrow_mut();
        let Some((text, cursor)) = texts.both(buffer, window) else { return Err(no_text(buffer)) };
        let source = text.name().to_owned();
        Editor { text, cursor }.operate(operator, span, keys, &source)
    };
    if let Some(value) = operated.register {
        let seat = sh.view_state.borrow().seat();
        sh.keymap.borrow_mut().seats.registers(seat).set(value, register, operator.keeps_text());
    }
    Ok(Edited { said: operated.said, not_typed: false, insert: operated.insert.is_some(), block: operated.insert.flatten() })
}

/// The motion of `name`: a command of a motion (`text.down`), or `f`,
/// `F`, `t` or `T` with the character `char`.
fn motion_of(name: &str, char: Option<&str>) -> mlua::Result<Motion> {
    if let Some(how) = FindHow::of(name) {
        let ch = char.and_then(key_char).ok_or_else(|| mlua::Error::runtime(format!("`{name}` finds one character")))?;
        return Ok(Motion::Find(Find { how, ch }));
    }
    Motion::named(name).ok_or_else(|| mlua::Error::runtime(format!("no motion of a text buffer is named `{name}`")))
}

/// Run `motion` on the text of `buffer` from the cursor of `window`.
fn run_motion_at(sh: &Shared, buffer: BufferId, window: WindowId, motion: Motion, moving: Moving) -> mlua::Result<()> {
    let mut texts = sh.texts.borrow_mut();
    let mut last = texts.last_find;
    let lines = texts.get(buffer).ok_or_else(|| no_text(buffer))?.lines().clone();
    let mut cursor = texts.cursor(window);
    cursor.clamp(&lines, true);
    motion.run(&lines, &mut cursor, moving, &mut last);
    texts.set_cursor(window, cursor);
    texts.last_find = last;
    Ok(())
}

/// The text of the focused window when the kernel can take its keys.
fn text_of(native: &Native) -> Option<BufferId> {
    native.text.as_ref().map(|text| text.buffer)
}

/// Run the motion of a key in the text buffer of the focused window, with
/// no call into Lua. False when Lua gave no text buffer for the seat.
pub(crate) fn run_motion(sh: &Shared, native: &Native, motion: Motion, count: Option<u32>) -> bool {
    let Some(buffer) = text_of(native) else { return false };
    run_motion_at(sh, buffer, native.window, motion, Moving { count, operator: false }).is_ok()
}

/// The span of `x` (`later`) or `X` from `cursor`, `times` characters on
/// its row, or none at the edge of the row.
fn chars_span(text: &Text, cursor: &Cursor, times: usize, later: bool) -> Option<Span> {
    let (row, col) = cursor.at();
    let (c0, c1) = if later { (col, (col + times).min(text.lines().len(row))) } else { (col.saturating_sub(times), col) };
    (c1 > c0).then_some(Span { kind: SpanKind::Char, r0: row, r1: row, c0, c1 })
}

/// Run the built-in edit `key` of a key in the text buffer that `native`
/// describes, after the keys of `typing`, with no call into Lua: what it
/// leaves to Lua. A listener of `textbuf.changed` hears the change at the
/// end of the turn.
pub(crate) fn edit(sh: &Shared, native: &Native, key: TextKey, binding: &crate::keymap::Binding, typing: &Typing, last: &str) -> Option<Vec<Done>> {
    let buffer = text_of(native)?;
    let window = native.window;
    let count = typing.count;
    let times = usize::try_from(count.unwrap_or(1).max(1)).unwrap_or(usize::MAX);
    let tick = sh.texts.borrow().get(buffer)?.tick();
    let edited = match key {
        TextKey::DeleteChar | TextKey::DeleteBefore => {
            let span = {
                let mut texts = sh.texts.borrow_mut();
                let (text, cursor) = texts.both(buffer, window)?;
                chars_span(text, cursor, times, key == TextKey::DeleteChar)
            };
            let Some(span) = span else { return Some(Vec::new()) };
            run_operator(sh, buffer, window, Operator::Delete, span, "", typing.register.as_deref()).ok()?
        }
        TextKey::Join => run_edit(sh, buffer, window, TextEdit::Join { count: times }).ok()?,
        TextKey::Tilde => run_edit(sh, buffer, window, TextEdit::Tilde { count: times }).ok()?,
        TextKey::Put | TextKey::PutBefore => {
            let before = key == TextKey::PutBefore;
            run_edit(sh, buffer, window, TextEdit::Put { before, register: typing.register.clone(), count: times }).ok()?
        }
        TextKey::Undo | TextKey::Redo => run_edit(sh, buffer, window, TextEdit::Undo { redo: key == TextKey::Redo, count: times }).ok()?,
        TextKey::Increment | TextKey::Decrement => {
            let by = i64::try_from(times).unwrap_or(i64::MAX);
            run_edit(sh, buffer, window, TextEdit::Increment { by: if key == TextKey::Increment { by } else { -by } }).ok()?
        }
    };
    let changed = tell_changed(sh, buffer, tick);
    if changed && key.repeats() && binding.joins.repeats == Repeat::Atom {
        let seat = sh.view_state.borrow().seat();
        sh.keymap.borrow_mut().seats.registers(seat).set_change(Change::Keys { keys: typing.keys_typed(last) });
    }
    Some(vec![Done { message: edited.said, ..Done::default() }])
}

/// `dd`, `yy`: the operator `operator` on `count` whole rows from the
/// cursor of the text buffer that `native` describes, with no call into
/// Lua. None when Lua takes the key. A listener of `textbuf.changed` hears
/// the change at the end of the turn.
pub(crate) fn operate_rows(sh: &Shared, native: &Native, operator: Operator, typing: &Typing, last: &str, repeats: bool) -> Option<Done> {
    let buffer = text_of(native)?;
    if operator == Operator::Change {
        return None;
    }
    let window = native.window;
    let times = usize::try_from(typing.times().unwrap_or(1).max(1)).unwrap_or(usize::MAX);
    let row = sh.texts.borrow().cursor(window).row;
    let span = Span { kind: SpanKind::Line, r0: row, r1: row.saturating_add(times - 1), c0: 0, c1: 0 };
    let tick = sh.texts.borrow().get(buffer)?.tick();
    let edited = run_operator(sh, buffer, window, operator, span, "", typing.register.as_deref()).ok()?;
    let changed = tell_changed(sh, buffer, tick);
    if changed && repeats {
        let seat = sh.view_state.borrow().seat();
        sh.keymap.borrow_mut().seats.registers(seat).set_change(Change::Keys { keys: typing.keys_typed(last) });
    }
    Some(Done { message: edited.said, ..Done::default() })
}

/// Whether the text of `buffer` changed since `tick`. A listener of
/// `textbuf.changed` hears it at the end of the turn, and with no listener
/// nothing is made.
fn tell_changed(sh: &Shared, buffer: BufferId, tick: u64) -> bool {
    let Some(now) = sh.texts.borrow().get(buffer).map(Text::tick) else { return false };
    if now == tick {
        return false;
    }
    if sh.view_state.borrow().listens(TextbufChanged::NAME) {
        sh.turn_end.tell(KernelEvent::TextbufChanged(TextbufChanged { tick: now }));
    }
    true
}

/// A row and a column of a text.
type Place = Many<(usize, usize)>;

functions! {
    /// Make the text of the text buffer `buffer`, named `name`, from
    /// `lines` (`{ text, id }` each), in place of the text it had. With
    /// `readonly`, the text cannot change, and an edit says `readonly`.
    fn textbuf_open(_, sh, buffer: BufferId, name: String, lines: Data<Vec<Line>>, readonly: Option<String>) -> () {
        let mut text = Text::of(lines.0);
        text.set_name(name);
        text.set_readonly(readonly);
        sh.texts.borrow_mut().put(buffer, text);
        Ok(())
    }
    /// Forget the text of `buffer`.
    fn textbuf_close(_, sh, buffer: BufferId) -> () {
        sh.texts.borrow_mut().remove(buffer);
        Ok(())
    }
    /// Read the lines of `buffer` again from `lines`: the undo of the text goes.
    fn textbuf_reset(_, sh, buffer: BufferId, lines: Data<Vec<Line>>) -> () {
        with_text_mut(&sh, buffer, |text| text.reset(lines.0))
    }
    /// The line count of `buffer`, its count of changes (`tick`), whether
    /// it differs from what was read (`modified`), whether a change is
    /// open (`open`), and how many changes `u` and `Ctrl-r` have left
    /// (`undos`, `redos`).
    fn textbuf_state(_, sh, buffer: BufferId) -> TextState {
        with_text(&sh, buffer, |text| {
            let (undos, redos) = text.steps();
            TextState { count: text.lines().count(), tick: text.tick(), modified: text.modified(), open: text.is_open(), undos, redos }
        })
    }
    /// The text of line `row` of `buffer` (from 1), or "" past the last line.
    fn textbuf_line(_, sh, buffer: BufferId, row: usize) -> String {
        with_text(&sh, buffer, |text| text.lines().line(row))
    }
    /// Line `row` of `buffer` with its id, or nil past the last line.
    fn textbuf_row(_, sh, buffer: BufferId, row: usize) -> Option<Line> {
        with_text(&sh, buffer, |text| {
            let lines = text.lines();
            (row >= 1 && row <= lines.count()).then(|| Line { text: lines.line(row), id: lines.id(row).cloned() })
        })
    }
    /// How many characters line `row` of `buffer` has.
    fn textbuf_len(_, sh, buffer: BufferId, row: usize) -> usize {
        with_text(&sh, buffer, |text| text.lines().len(row))
    }
    /// Each line of `buffer` with its id.
    fn textbuf_lines(_, sh, buffer: BufferId) -> Vec<Line> {
        with_text(&sh, buffer, |text| text.lines().to_vec())
    }
    /// The lines of `buffer` as its kind read them: none for an empty listing.
    fn textbuf_base(_, sh, buffer: BufferId) -> Vec<Line> {
        with_text(&sh, buffer, Text::base)
    }
    /// The text of `buffer` from (`r0`, `c0`) up to (`r1`, `c1`), the end
    /// left out, the lines joined by "\n". Columns count characters from 0.
    fn textbuf_span(_, sh, buffer: BufferId, r0: usize, c0: usize, r1: usize, c1: usize) -> String {
        with_text(&sh, buffer, |text| text.lines().span((r0, c0), (r1, c1)))
    }
    /// Put `text` in place of the text of `buffer` from (`r0`, `c0`) up
    /// to (`r1`, `c1`). The first line keeps its id, and each line that
    /// `text` makes is new. Gives the row and the column where `text` ends.
    fn textbuf_splice(_, sh, buffer: BufferId, r0: usize, c0: usize, r1: usize, c1: usize, text: String) -> Place {
        with_text_mut(&sh, buffer, |t| Many(t.edit().replace((r0, c0), (r1, c1), &text)))
    }
    /// Take the lines `r0` to `r1` out of `buffer`, and give them. With no
    /// line left, the text is one empty line.
    fn textbuf_delete_rows(_, sh, buffer: BufferId, r0: usize, r1: usize) -> Vec<Line> {
        with_text_mut(&sh, buffer, |text| text.edit().delete_rows(r0, r1))
    }
    /// Put `lines` before line `at` of `buffer` (after the last with the
    /// count + 1). Into one empty line with no id, they take its place.
    fn textbuf_insert_rows(_, sh, buffer: BufferId, at: usize, lines: Data<Vec<Line>>) -> () {
        with_text_mut(&sh, buffer, |text| text.edit().insert_rows(at, lines.0))
    }
    /// Start a change of `buffer` with the cursor at (`row`, `col`): the
    /// edits up to `textbuf_finish` are one step of its undo.
    fn textbuf_begin(_, sh, buffer: BufferId, row: usize, col: usize) -> () {
        with_text_mut(&sh, buffer, |text| text.begin((row, col)))
    }
    /// End the change of `buffer`. Gives true when the text changed.
    fn textbuf_finish(_, sh, buffer: BufferId) -> bool {
        with_text_mut(&sh, buffer, Text::finish)
    }
    /// The cursor of the window `window` on its text: `row` from 1, `col`
    /// from 0, the first row shown (`top`), the column that a move up or
    /// down wants (`want`) and the rows shown (`height`).
    fn textbuf_cursor(_, sh, window: WindowId) -> Cursor {
        Ok(sh.texts.borrow().cursor(window))
    }
    /// Put the cursor of the window `window`.
    fn textbuf_cursor_set(_, sh, window: WindowId, cursor: Data<Cursor>) -> () {
        sh.texts.borrow_mut().set_cursor(window, cursor.0);
        Ok(())
    }
    /// Run the motion `name` (`text.word_next`, or `f`, `F`, `t`, `T` with
    /// the character `char`) `count` times from the cursor of `window` on
    /// the text of `buffer`. With `operator`, an operator waits for it.
    fn textbuf_move(_, sh, buffer: BufferId, window: WindowId, name: String, count: Option<u32>, operator: Option<bool>, char: Option<String>) -> () {
        let motion = motion_of(&name, char.as_deref())?;
        run_motion_at(&sh, buffer, window, motion, Moving { count, operator: operator.unwrap_or(false) })
    }
    /// The word under the cursor of `window` on the text of `buffer`
    /// (`iw`, or `iW` with `big`), with `around` the spaces after it or
    /// before it (`aw`, `aW`). Nil on an empty line.
    fn textbuf_word(_, sh, buffer: BufferId, window: WindowId, around: bool, big: bool) -> Option<Word> {
        let texts = sh.texts.borrow();
        let lines = texts.get(buffer).ok_or_else(|| no_text(buffer))?.lines();
        Ok(word_object(lines, &texts.cursor(window), around, big).map(|(c0, c1)| Word { c0, c1 }))
    }
    /// Add `by` to the number at or after column `col` of `text`, up to
    /// column `limit`. A sign before it counts, and its decimals and its
    /// leading zeros stay. Nil when no number is there.
    fn textbuf_add_number(_, _sh, text: String, col: usize, by: i64, limit: Option<usize>) -> Option<Numbered> {
        Ok(add_number(&text, col, by, limit).map(|(text, col)| Numbered { text, col }))
    }
    /// Run the edit `edit` of a key at the cursor of `window` on the text of
    /// `buffer`. Gives the message to show, if any.
    fn textbuf_edit(_, sh, buffer: BufferId, window: WindowId, edit: Data<TextEdit>) -> Edited {
        run_edit(&sh, buffer, window, edit.0)
    }
    /// Run the operator `operator` on `span` of the text of `buffer`, from
    /// the cursor of `window`, into the register `register`. `keys` are the
    /// keys of the motion (`cw` keeps the spaces after the word). Gives
    /// the message, and whether insert mode goes on (`c`).
    fn textbuf_operate(_, sh, buffer: BufferId, window: WindowId, operator: Data<Operator>, span: Data<Span>, keys: Option<String>, register: Option<String>) -> Edited {
        run_operator(&sh, buffer, window, operator.0, span.0, keys.as_deref().unwrap_or_default(), register.as_deref())
    }
}

