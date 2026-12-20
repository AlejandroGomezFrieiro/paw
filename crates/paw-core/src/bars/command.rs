//! The command row while no prompt is on it: the message of now, or the
//! keys worth knowing here. The keys that wait show once, in the status
//! row. Lua describes the keys
//! (`paw.views.cmdline`), the kernel keeps the messages
//! (`crate::messages`), and the kernel draws the row. A message of the
//! kernel shows with no call into Lua.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::messages::{Message, Report};
use paw_scene::cells::{fit, text_width};


/// A key and what it does, on the key bar.
pub(crate) type KeyHint = (String, String);

/// The command row as Lua describes it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CommandRow {
    /// Insert mode with the key bar on: a message goes to the right end,
    /// and the keys keep the rest.
    #[serde(default)]
    pub insert: bool,
    /// The key bar is on (`paw.opt.keybar`).
    #[serde(default)]
    pub keybar: bool,
    /// The keys worth knowing here. An entry with the key `?` goes last.
    #[serde(default)]
    pub keys: Vec<KeyHint>,
    /// The topic of `:help` of the view with the keys.
    #[serde(default)]
    pub help: Option<String>,
    /// How to see every message: `<key> or :messages`, or `:messages`.
    pub messages: String,
    /// The prompt and the text typed in it, which the kernel draws in place
    /// of the rest while the Lua heap is full and Lua draws no frame.
    #[serde(default)]
    pub prompt: Option<String>,
    /// The separator between two keys.
    pub dot: String,
    pub ellipsis: String,
}

/// What the row draws: text at a column, in a highlight group.
pub(crate) trait Row {
    /// The columns of the row.
    fn width(&self) -> i32;
    /// Draw `text` from column `x`: gives the columns that it takes.
    fn text(&mut self, x: i32, text: &str, style: &str) -> i32;
}

/// The keys of `keys` from column `x`, as many as fit in `room` columns,
/// with the entry `?` last. Gives the columns used.
pub(crate) fn draw_keys(row: &mut dyn Row, x: i32, keys: &[KeyHint], room: i32, dot: &str) -> i32 {
    let (last, list): (Vec<&KeyHint>, Vec<&KeyHint>) = keys.iter().partition(|(key, _)| key == "?");
    let last = last.last();
    let room = last.map_or(room, |(key, text)| room - text_width(key) - text_width(text) - 4);
    let sep = format!(" {dot} ");
    let mut at = x;
    let put = |row: &mut dyn Row, (key, text): &KeyHint, at: &mut i32| {
        if *at > x {
            *at += row.text(*at, &sep, "KeyBarSep");
        }
        *at += row.text(*at, key, "KeyBarKey");
        *at += row.text(*at, &format!(" {text}"), "KeyBarText");
    };
    for entry in list {
        let need = text_width(&entry.0) + text_width(&entry.1) + 1 + if at > x { 3 } else { 0 };
        if at + need > x + room {
            break;
        }
        put(row, entry, &mut at);
    }
    if let Some(entry) = last {
        put(row, entry, &mut at);
    }
    at - x
}

impl CommandRow {
    /// The key that shows every message, without the command after it.
    fn messages_key(&self) -> &str {
        self.messages.split_once(" or ").map_or(":messages", |(key, _)| key)
    }

    /// Draw the row with `shown`, the message of now, `report`, the counts
    /// of the side messages when `shown` is the report of a turn, and
    /// `unread`, an error that the messages were not read for.
    pub(crate) fn draw(&self, row: &mut dyn Row, shown: Option<&Message>, report: Option<Report>, unread: bool) {
        let w = row.width();
        if let Some(prompt) = &self.prompt {
            row.text(0, prompt, "Normal");
            return;
        }
        if let Some(message) = shown {
            self.draw_message(row, message, report.and_then(aside));
        } else if self.keybar {
            let mut room = w - 2;
            if unread {
                let key = self.messages_key();
                let used = text_width(key) + 12;
                let x = w - used;
                let x = x + row.text(x, key, "KeyBarKey") + 1;
                row.text(x, "last error", "Error");
                room = w - used - 3;
            } else if let Some(help) = &self.help {
                let hint = format!(":help {help}");
                let used = text_width(&hint);
                if used + 40 < room {
                    row.text(w - used - 1, &hint, "KeyBarText");
                    room -= used + 3;
                }
            }
            draw_keys(row, 1, &self.keys, room, &self.dot);
        }
    }

    fn draw_message(&self, row: &mut dyn Row, message: &Message, aside: Option<(String, &'static str)>) {
        let w = row.width();
        let first = message.text.lines().next().unwrap_or("");
        let style = message.level.style();
        if self.insert && self.keybar && !self.keys.is_empty() {
            let share = w * 2 / 5;
            let shown = if text_width(first) > share { fit(first, share, &self.ellipsis) } else { first.to_owned() };
            let used = text_width(&shown);
            row.text(w - used - 1, &shown, style);
            draw_keys(row, 1, &self.keys, w - used - 4, &self.dot);
            return;
        }
        let more = if message.text.contains('\n') || message.level == crate::messages::Level::Error {
            format!("  {} shows it all", self.messages)
        } else {
            String::new()
        };
        let counted = aside.as_ref().map_or(0, |(text, _)| text_width(text));
        let room = (w - text_width(&more) - counted - 1).max(10);
        let text = if text_width(first) > room { fit(first, room, &self.ellipsis) } else { first.to_owned() };
        let mut used = row.text(0, &text, style);
        if let Some((text, style)) = &aside {
            used += row.text(used, text, style);
        }
        if !more.is_empty() {
            row.text(used, &more, "Dim");
        }
    }
}

/// The count of the side messages of a report, as the command row shows it
/// after the report, and its style: "Error" when an error is among them.
/// None when no warning or error came after the report.
fn aside(report: Report) -> Option<(String, &'static str)> {
    let plural = |count: u32, word: &str| format!("{count} {word}{}", if count == 1 { "" } else { "s" });
    let counts: Vec<String> = [(report.errors, "error"), (report.warnings, "warning")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| plural(count, word))
        .collect();
    if counts.is_empty() {
        return None;
    }
    let style = if report.errors > 0 { "Error" } else { "Dim" };
    Some((format!(" (+{}: :messages)", counts.join(", ")), style))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::Level;

    /// A row of text: what each draw put where, and in which group.
    struct Text {
        cells: Vec<char>,
        styles: Vec<String>,
    }

    impl Text {
        fn new(width: usize) -> Self {
            Self { cells: vec![' '; width], styles: vec![String::new(); width] }
        }

        fn shown(&self) -> String {
            self.cells.iter().collect::<String>().trim_end().to_owned()
        }
    }

    impl Row for Text {
        fn width(&self) -> i32 {
            crate::cast::column(self.cells.len())
        }

        fn text(&mut self, x: i32, text: &str, style: &str) -> i32 {
            for (at, ch) in (crate::cast::count(x)..).zip(text.chars()) {
                if let Some(cell) = self.cells.get_mut(at) {
                    *cell = ch;
                    self.styles[at] = style.to_owned();
                }
            }
            text_width(text)
        }
    }

    fn row() -> CommandRow {
        CommandRow {
            keybar: true,
            keys: vec![("i".into(), "insert".into()), ("?".into(), "keys".into())],
            messages: "<Space>m or :messages".into(),
            dot: "·".into(),
            ellipsis: "…".into(),
            ..CommandRow::default()
        }
    }

    fn message(text: &str, level: Level) -> Message {
        Message { serial: 1, text: text.into(), level, time: 0.0 }
    }

    #[test]
    fn the_row_shows_the_message_else_an_unread_error_else_the_keys() {
        let rows: [(&str, Option<Message>, bool, &str); 4] = [
            ("a message", Some(message("saved", Level::Info)), false, "saved"),
            ("an error says how to read it", Some(message("failed\nat line 2", Level::Error)), false, "failed  <Space>m or :messages shows it all"),
            ("an unread error", None, true, " i insert · ? keys            <Space>m last error"),
            ("the keys", None, false, " i insert · ? keys"),
        ];
        for (what, shown, unread, want) in rows {
            let mut text = Text::new(50);
            row().draw(&mut text, shown.as_ref(), None, unread);
            assert_eq!(text.shown(), want, "{what}");
        }
    }

    #[test]
    fn a_prompt_that_lua_cannot_draw_takes_the_row_in_place_of_the_message() {
        let mut text = Text::new(30);
        CommandRow { prompt: Some(":w song".into()), ..row() }.draw(&mut text, Some(&message("the Lua heap is full", Level::Warn)), None, true);
        assert_eq!(text.shown(), ":w song");
    }

    #[test]
    fn a_long_message_is_cut_to_the_row_in_its_level_colour() {
        let mut text = Text::new(20);
        row().draw(&mut text, Some(&message(&"x".repeat(40), Level::Warn)), None, false);
        assert_eq!(text.shown(), format!("{}…", "x".repeat(18)));
        assert_eq!(text.styles[0], "Warn");
    }

    #[test]
    fn keys_that_do_not_fit_go_and_the_entry_of_help_stays() {
        let keys = vec![("a".into(), "first".into()), ("b".into(), "second".into()), ("?".into(), "keys".into())];
        let mut text = Text::new(30);
        let used = draw_keys(&mut text, 0, &keys, 20, "·");
        assert_eq!(text.shown(), "a first · ? keys");
        assert_eq!(used, 16);
    }
}
