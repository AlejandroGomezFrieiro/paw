//! The messages of the program: what `paw.notify` and the actions of the
//! kernel say. The kernel keeps the last [`KEEP`] of them (`:messages`
//! reads them through `paw.api.messages`), and the command row shows the
//! last one until its time passes. A message of the kernel needs no Lua:
//! the kernel draws the command row itself (`crate::bars`).
//!
//! In a turn with input of the user, the messages of the action are its
//! report. A message that the end of the turn gives (an event handler, the
//! warnings of the kernel) is a side message: it goes to the list and the
//! log, and the command row keeps the report with a count of the side
//! messages after it (ADR 0233).

use std::collections::VecDeque;
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::clock::ScheduleTime;

/// The most messages that the kernel keeps.
pub(crate) const KEEP: usize = 500;

/// How long the message of work that ended stays on the command row when no
/// key comes.
const ENDED_SHOWN: Duration = Duration::from_secs(86_400);

/// How long an error stays named on the command row while it is not read.
const ERROR_NAMED: Duration = Duration::from_secs(60);

/// How important a message is. A level that Lua gives and that is not one
/// of these is `Info`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "MessageLevel")]
pub(crate) enum Level {
    Debug,
    Warn,
    Error,
    #[default]
    #[serde(other)]
    Info,
}

impl Level {
    /// The highlight group of a message of this level on the command row.
    pub(crate) const fn style(self) -> &'static str {
        match self {
            Self::Debug | Self::Info => "Info",
            Self::Warn => "Warn",
            Self::Error => "Error",
        }
    }

    /// The level of the log that keeps a message of this level.
    pub(crate) const fn log_level(self) -> tracing::Level {
        match self {
            Self::Debug => tracing::Level::DEBUG,
            Self::Info => tracing::Level::INFO,
            Self::Warn => tracing::Level::WARN,
            Self::Error => tracing::Level::ERROR,
        }
    }
}

/// A message: its text, its level, when it came (`paw.api.now`, in
/// milliseconds) and its number, which counts from 1 and only goes up.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Message {
    pub serial: u64,
    pub text: String,
    pub level: Level,
    pub time: f64,
}

/// The message on the command row, when it goes, and whether the next key
/// takes it off too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    serial: u64,
    until: ScheduleTime,
    goes_at_key: bool,
}

/// Where a turn is, for its messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// No input of the user: each message shows.
    #[default]
    Free,
    /// The action of an input runs: each message shows, and is the report.
    Action,
    /// The end of a turn with input: a message shows only when the action
    /// gave no report.
    Side,
}

/// The report of the last turn with input, and the side messages that
/// came after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Report {
    pub serial: u64,
    pub warnings: u32,
    pub errors: u32,
}

/// The messages so far, the one shown, and the errors that were read.
#[derive(Debug)]
pub(crate) struct Messages {
    list: VecDeque<Message>,
    next: u64,
    shown: Option<Shown>,
    phase: Phase,
    /// The input of the action is a key: a silent key gets the words of its
    /// step, a click, a drag or a paste does not.
    by_key: bool,
    /// The edits of the action were put back: the next message replaces
    /// its report, also at the end of the turn.
    put_back: bool,
    /// The report of the last turn with input, while one came.
    report: Option<Report>,
    /// The number of the last message when the messages were last read
    /// (`:messages`): an error at or before it is read.
    read: u64,
    /// How long a message stays on the command row (`paw.opt.message_time`).
    show_for: Duration,
}

impl Default for Messages {
    fn default() -> Self {
        Self { list: VecDeque::new(), next: 1, shown: None, phase: Phase::Free, by_key: false, put_back: false, report: None, read: 0, show_for: Duration::from_secs(4) }
    }
}

impl Messages {
    /// Keep a message that came at `now`, and show it, unless it is a side
    /// message of a turn whose report is shown. Gives the message.
    pub(crate) fn push(&mut self, text: String, level: Level, now: ScheduleTime) -> &Message {
        let serial = self.next;
        if !self.counted_aside(level) {
            self.shown = Some(Shown { serial, until: now + self.show_for, goes_at_key: false });
            if self.phase == Phase::Action || std::mem::take(&mut self.put_back) {
                self.report = Some(Report { serial, ..Report::default() });
            }
        }
        self.keep(text, level, now)
    }

    /// Keep the message of work in the background that ended at `now`, such
    /// as an export or a measure of the mix. It is never a side message of
    /// the action of the turn, and it stays on the command row until the
    /// next key: the user may look away while the work runs.
    pub(crate) fn push_ended(&mut self, text: String, level: Level, now: ScheduleTime) -> &Message {
        let serial = self.next;
        self.shown = Some(Shown { serial, until: now + ENDED_SHOWN, goes_at_key: true });
        self.keep(text, level, now)
    }

    fn keep(&mut self, text: String, level: Level, now: ScheduleTime) -> &Message {
        if self.list.len() >= KEEP {
            self.list.pop_front();
        }
        let serial = self.next;
        self.next += 1;
        self.list.push_back(Message { serial, text, level, time: now.as_ms() });
        self.list.back().expect("a message was pushed")
    }

    /// Count a message of `level` against the report on the command row
    /// when it is a side message. True when it was: it does not show.
    fn counted_aside(&mut self, level: Level) -> bool {
        let shown = self.shown.map(|shown| shown.serial);
        let Some(report) = self.report.as_mut().filter(|report| self.phase == Phase::Side && shown == Some(report.serial)) else {
            return false;
        };
        match level {
            Level::Warn => report.warnings += 1,
            Level::Error => report.errors += 1,
            Level::Debug | Level::Info => {}
        }
        true
    }

    /// An input of the user came: its action runs now, and its messages are
    /// the report of the turn. `by_key` when the input is a key.
    pub(crate) fn action_starts(&mut self, by_key: bool) {
        self.phase = Phase::Action;
        self.by_key = by_key;
        self.put_back = false;
        self.report = None;
    }

    /// The edits of the action were put back (an `edit.before` handler
    /// refused them): its report is not true. It leaves the command row,
    /// and the next message is the report, also a message of the end of
    /// the turn.
    pub(crate) fn step_put_back(&mut self) {
        if self.phase == Phase::Free {
            return;
        }
        if let Some(report) = self.report.take()
            && self.shown.is_some_and(|shown| shown.serial == report.serial)
        {
            self.shown = None;
        }
        self.put_back = true;
    }

    /// The end of a turn starts: the messages that come now are side
    /// messages of the action's report. Nothing changes in a turn with no
    /// input.
    pub(crate) fn turn_ends(&mut self) {
        if self.phase == Phase::Action {
            self.phase = Phase::Side;
        }
    }

    /// The turn is closed: the next messages show until the next input.
    pub(crate) fn turn_closed(&mut self) {
        self.phase = Phase::Free;
        self.put_back = false;
    }

    /// True while the action of a key runs and gave no message yet.
    pub(crate) fn key_silent(&self) -> bool {
        self.phase == Phase::Action && self.by_key && self.report.is_none()
    }

    /// The report on the command row, with its count of side messages.
    pub(crate) fn shown_report(&self) -> Option<Report> {
        let shown = self.shown?.serial;
        self.report.filter(|report| report.serial == shown)
    }

    /// Show the last message on the command row again when it has `text`
    /// and `level`. True when it did. With `at_key`, or when it was marked
    /// before, the next key takes it off again.
    pub(crate) fn show_again(&mut self, text: &str, level: Level, now: ScheduleTime, at_key: bool) -> bool {
        let Some(last) = self.list.back().filter(|m| m.text == text && m.level == level) else { return false };
        let serial = last.serial;
        let marked = self.shown.is_some_and(|shown| shown.serial == serial && shown.goes_at_key);
        self.shown = Some(Shown { serial, until: now + self.show_for, goes_at_key: at_key || marked });
        true
    }

    /// The number of the last message, or 0 before the first.
    pub(crate) fn last_serial(&self) -> u64 {
        self.next - 1
    }

    /// The messages that the kernel keeps, oldest first.
    pub(crate) fn list(&self) -> impl ExactSizeIterator<Item = &Message> {
        self.list.iter()
    }

    /// The message on the command row.
    pub(crate) fn shown(&self) -> Option<&Message> {
        let serial = self.shown?.serial;
        self.list.iter().rev().find(|m| m.serial == serial)
    }

    /// Take the message off the command row. With `serial`, only when it
    /// is that message. True when one went.
    pub(crate) fn clear(&mut self, serial: Option<u64>) -> bool {
        let goes = self.shown.is_some_and(|shown| serial.is_none_or(|serial| shown.serial == serial));
        if goes {
            self.shown = None;
        }
        goes
    }

    /// The next key takes the message `serial` off the command row, when
    /// it is still the one shown.
    pub(crate) fn clear_at_key(&mut self, serial: u64) {
        if let Some(shown) = self.shown.as_mut().filter(|shown| shown.serial == serial) {
            shown.goes_at_key = true;
        }
    }

    /// A key came: the message that goes at a key leaves the command row.
    /// True when one went.
    pub(crate) fn key_came(&mut self) -> bool {
        let goes = self.shown.is_some_and(|shown| shown.goes_at_key);
        if goes {
            self.shown = None;
        }
        goes
    }

    /// Take the message off the command row when its time passed at `now`.
    /// True when one went.
    pub(crate) fn expire(&mut self, now: ScheduleTime) -> bool {
        let due = self.shown.is_some_and(|shown| shown.until <= now);
        if due {
            self.shown = None;
        }
        due
    }

    /// When the message on the command row goes.
    pub(crate) fn due(&self) -> Option<ScheduleTime> {
        self.shown.map(|shown| shown.until)
    }

    /// How long a message stays on the command row from now on.
    pub(crate) fn show_for(&mut self, time: Duration) {
        self.show_for = time;
    }

    /// Forget the messages so far, and take the one shown off the command
    /// row. The numbers of the messages that come go on from the last.
    pub(crate) fn forget(&mut self) {
        self.list.clear();
        self.shown = None;
    }

    /// Count each error so far as read: the command row stops naming it.
    pub(crate) fn read_errors(&mut self) {
        self.read = self.next - 1;
    }

    /// The last error, when it is not read and came less than a minute
    /// before `now`. Only the last 50 messages count.
    pub(crate) fn unread_error(&self, now: ScheduleTime) -> Option<&Message> {
        let last = self.list.iter().rev().take(50).find(|m| m.level == Level::Error)?;
        let recent = now.as_ms() - last.time < ERROR_NAMED.as_secs_f64() * 1000.0;
        (last.serial > self.read && recent).then_some(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::at;

    #[test]
    fn a_message_shows_until_its_time_passes_and_stays_in_the_list() {
        let mut messages = Messages::default();
        messages.show_for(Duration::from_millis(100));
        messages.push("saved".into(), Level::Info, at(0));
        assert_eq!(messages.due(), Some(at(100)));
        assert!(!messages.expire(at(99)), "still shown before its time");
        assert!(messages.expire(at(100)), "gone at its time");
        assert!(messages.shown().is_none());
        assert_eq!(messages.list().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["saved"]);
    }

    #[test]
    fn the_list_keeps_the_last_messages_and_their_numbers_go_on() {
        let mut messages = Messages::default();
        for i in 0..=KEEP {
            messages.push(format!("m{i}"), Level::Info, at(0));
        }
        assert_eq!(messages.list().len(), KEEP);
        assert_eq!(messages.list().next().map(|m| m.serial), Some(2), "the first went");
        assert_eq!(messages.shown().map(|m| m.text.as_str()), Some("m500"));
    }

    #[test]
    fn a_clear_of_one_message_leaves_a_later_one() {
        let mut messages = Messages::default();
        let first = messages.push("one".into(), Level::Info, at(0)).serial;
        messages.push("two".into(), Level::Info, at(0));
        assert!(!messages.clear(Some(first)), "the first is no longer shown");
        assert_eq!(messages.shown().map(|m| m.text.as_str()), Some("two"));
        assert!(messages.clear(None));
    }

    #[test]
    fn an_error_is_named_until_it_is_read_or_a_minute_passes() {
        let mut messages = Messages::default();
        messages.push("failed".into(), Level::Error, at(0));
        messages.push("later".into(), Level::Info, at(10));
        assert_eq!(messages.unread_error(at(20)).map(|m| m.text.as_str()), Some("failed"));
        assert!(messages.unread_error(at(60_000)).is_none(), "a minute later");
        messages.read_errors();
        assert!(messages.unread_error(at(20)).is_none(), "read");
        messages.push("again".into(), Level::Error, at(30));
        assert_eq!(messages.unread_error(at(40)).map(|m| m.text.as_str()), Some("again"));
    }

    #[test]
    fn the_next_key_takes_only_a_message_that_was_marked_and_is_still_shown() {
        let mut messages = Messages::default();
        let first = messages.push("one".into(), Level::Info, at(0)).serial;
        assert!(!messages.key_came(), "nothing is marked");
        assert!(messages.shown().is_some());
        messages.clear_at_key(first);
        messages.push("two".into(), Level::Info, at(0));
        assert!(!messages.key_came(), "the mark was for the first, and a later message is shown");
        let second = messages.shown().map(|m| m.serial).unwrap();
        messages.clear_at_key(second);
        assert!(messages.key_came());
        assert!(messages.shown().is_none());
    }

    #[test]
    fn a_message_shown_again_keeps_its_mark() {
        let mut messages = Messages::default();
        let serial = messages.push("full".into(), Level::Warn, at(0)).serial;
        messages.clear_at_key(serial);
        assert!(messages.show_again("full", Level::Warn, at(10), false));
        assert!(messages.key_came(), "marked before, marked after");
        assert!(messages.show_again("full", Level::Warn, at(20), false));
        assert!(!messages.key_came(), "a message that was not shown has no mark");
        assert!(messages.show_again("full", Level::Warn, at(30), true));
        assert!(messages.key_came(), "a view that takes the message at a key marks it again");
    }

    #[test]
    fn the_message_of_work_that_ended_shows_at_the_end_of_a_turn_with_an_action_and_stays_until_a_key() {
        let mut messages = Messages::default();
        messages.show_for(Duration::from_millis(100));
        messages.action_starts(true);
        messages.push("moved 3 notes".into(), Level::Info, at(0));
        messages.turn_ends();
        messages.push("a side message".into(), Level::Info, at(0));
        assert_eq!(messages.shown().map(|m| m.text.as_str()), Some("moved 3 notes"), "a side message does not show");
        messages.push_ended("mix (song, 5:25): LUFS -12.9".into(), Level::Info, at(0));
        messages.turn_closed();
        assert_eq!(messages.shown().map(|m| m.text.as_str()), Some("mix (song, 5:25): LUFS -12.9"), "the end of the work shows");
        assert!(!messages.expire(at(60_000)), "a minute later it is still shown");
        assert!(messages.key_came(), "the next key takes it off");
    }

    /// A turn: whether an input starts it, what its action says, whether
    /// the turn closes before its end gives a warning and an error, and
    /// whether the end puts back the edits of the action first.
    struct Turn {
        what: &'static str,
        input: bool,
        said: Option<&'static str>,
        closed: bool,
        put_back: bool,
    }

    #[test]
    fn the_command_row_keeps_the_report_of_an_input_and_counts_the_messages_of_the_end() {
        let rows = [
            (Turn { what: "a report", input: true, said: Some("undid Add"), closed: false, put_back: false }, "undid Add", Some((1, 1))),
            (Turn { what: "no input", input: false, said: Some("saved"), closed: false, put_back: false }, "a note", None),
            (Turn { what: "an input that said nothing", input: true, said: None, closed: false, put_back: false }, "a note", None),
            (Turn { what: "a turn closed before", input: true, said: Some("undid Add"), closed: true, put_back: false }, "a note", None),
            (Turn { what: "a refused edit", input: true, said: Some("added the part D"), closed: false, put_back: true }, "a warning", Some((0, 1))),
        ];
        for (turn, shown, counts) in rows {
            let mut messages = Messages::default();
            if turn.input {
                messages.action_starts(true);
            }
            if let Some(text) = turn.said {
                messages.push(text.into(), Level::Info, at(0));
            }
            if turn.closed {
                messages.turn_closed();
            }
            messages.turn_ends();
            if turn.put_back {
                messages.step_put_back();
            }
            messages.push("a warning".into(), Level::Warn, at(0));
            messages.push("an error".into(), Level::Error, at(0));
            messages.push("a note".into(), Level::Info, at(0));
            let what = turn.what;
            assert_eq!(messages.shown().map(|m| m.text.as_str()), Some(shown), "{what}: the message shown");
            let got = messages.shown_report().map(|report| (report.warnings, report.errors));
            assert_eq!(got, counts, "{what}: the counts after the report");
            assert_eq!(messages.list().len(), 3 + usize::from(turn.said.is_some()), "{what}: every message is in the list");
        }
    }

    #[test]
    fn a_level_that_is_not_known_is_info() {
        let level: Level = serde_json::from_str("\"notice\"").unwrap();
        assert_eq!(level, Level::Info);
    }
}
