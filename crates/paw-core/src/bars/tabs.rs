//! The tab line along the top of the screen: a label for each tab, the
//! current one bright, and the sections of the tab line at its right end.
//! Lua describes it at a whole frame (`paw.api.tabrow_set`). The kernel
//! draws it as a live part, so a bound value at its right end (the clock)
//! moves with no call into Lua.

use schemars::JsonSchema;
use serde::Deserialize;

use paw_scene::cells::text_width;

use super::command::Row;
use super::status::{Line, SegmentError, StatusRow, StatusRowIn};

/// The tab line as Lua describes it.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TabRowIn {
    /// The label of each tab, in order.
    pub tabs: Vec<String>,
    /// The number of the current tab, from 1.
    pub current: usize,
    /// What goes before the label of the current tab.
    pub mark: String,
    /// The sections at the right end, as for the status row.
    #[serde(default)]
    pub right: Option<StatusRowIn>,
}

/// The tab line that the kernel draws.
#[derive(Default)]
pub(crate) struct TabRow {
    tabs: Vec<String>,
    current: usize,
    mark: String,
    /// The sections at the right end. Only the right side of the row
    /// shows.
    right: Option<StatusRow>,
}

impl TabRow {
    /// Take the description of Lua. The sections at the right end keep
    /// what they measured over time (the average load), as the status row
    /// does.
    pub(crate) fn set(&mut self, row: TabRowIn) -> Result<(), SegmentError> {
        match row.right {
            Some(described) => self.right.get_or_insert_default().set(described)?,
            None => self.right = None,
        }
        self.tabs = row.tabs;
        self.current = row.current;
        self.mark = row.mark;
        Ok(())
    }

    /// The sections at the right end, as Lua described them.
    pub(crate) fn right(&self) -> Option<&StatusRow> {
        self.right.as_ref()
    }

    /// The sections at the right end, to fit with the values of now.
    pub(crate) fn right_mut(&mut self) -> Option<&mut StatusRow> {
        self.right.as_mut()
    }

    /// The text of the label of the tab number `number`, from 1.
    fn label(&self, number: usize, title: &str) -> String {
        let mark = if number == self.current { self.mark.as_str() } else { " " };
        format!("{mark}{number} {title} ")
    }

    /// Draw the row on `row`, filled before: the labels from the left,
    /// then `right` (the right side of the fitted sections) at the right
    /// end when it has room after the labels.
    pub(crate) fn draw(&self, row: &mut dyn Row, right: Option<&Line>) {
        let width = row.width();
        let mut x = 0;
        for (index, title) in self.tabs.iter().enumerate() {
            let number = index + 1;
            let style = if number == self.current { "TitleBarNameFocus" } else { "TitleBarName" };
            x += row.text(x, &self.label(number, title), style) + 1;
        }
        let Some(line) = right else { return };
        let used: i32 = line.right.iter().map(|(text, _)| text_width(text)).sum();
        let mut at = width - used - 1;
        if used > 0 && at > x {
            for (text, style) in &line.right {
                at += row.text(at, text, style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of text.
    struct Text {
        cells: Vec<char>,
    }

    impl Row for Text {
        fn width(&self) -> i32 {
            i32::try_from(self.cells.len()).unwrap_or(i32::MAX)
        }

        fn text(&mut self, x: i32, text: &str, _: &str) -> i32 {
            for (at, ch) in (usize::try_from(x).unwrap_or(0)..).zip(text.chars()) {
                if let Some(cell) = self.cells.get_mut(at) {
                    *cell = ch;
                }
            }
            text_width(text)
        }
    }

    fn row(tabs: &[&str], current: usize) -> TabRow {
        TabRow { tabs: tabs.iter().map(|title| (*title).to_string()).collect(), current, mark: "*".into(), right: None }
    }

    fn line(right: &[&str]) -> Line {
        Line { left: Vec::new(), right: right.iter().map(|text| ((*text).to_string(), "Title".to_string())).collect() }
    }

    fn drawn(tabs: &TabRow, width: usize, right: Option<&Line>) -> String {
        let mut text = Text { cells: vec![' '; width] };
        tabs.draw(&mut text, right);
        text.cells.into_iter().collect()
    }

    #[test]
    fn the_tab_line_marks_the_current_tab_and_puts_its_sections_at_the_right_end_when_they_fit() {
        let cases = [
            (row(&["Song", "Mix"], 2), 24, None, " 1 Song  *2 Mix"),
            (row(&["Song", "Mix"], 1), 24, Some(line(&["12:00"])), "*1 Song   2 Mix   12:00"),
            (row(&["Song", "Mix"], 1), 18, Some(line(&["12:00"])), "*1 Song   2 Mix"),
        ];
        for (tabs, width, right, want) in cases {
            assert_eq!(drawn(&tabs, width, right.as_ref()).trim_end(), want, "{width} columns, {right:?}");
        }
    }
}
