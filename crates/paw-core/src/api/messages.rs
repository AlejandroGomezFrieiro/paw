//! `paw.api`: the messages of the program (`crate::messages`). `paw.notify`
//! gives a message here, and an action of the kernel gives one with
//! [`Shared::notify`]. `:messages` reads the list.

use std::io::Write;
use std::time::Duration;

use crate::messages::{Level, Message};

use super::Shared;
use super::typed::Data;

impl Shared {
    /// A key came: the message that goes at a key leaves the command row,
    /// and the row draws again. True when one went.
    pub(crate) fn key_came(&self) -> bool {
        let went = self.messages.borrow_mut().key_came();
        if went {
            self.screen.kernel_live.set(true);
        }
        went
    }

    /// Give a message: keep it, write it to the log with the target `lua`,
    /// and show it on the command row. Without a terminal it also goes to
    /// stderr. A standard error that cannot be written cannot say so. A message of
    /// the kernel needs no Lua: the kernel draws the command row.
    pub(crate) fn notify(&self, text: String, level: Level) -> Message {
        let message = self.messages.borrow_mut().push(text, level, self.clock.now()).clone();
        self.said(message)
    }

    /// Give the message of work in the background that ended, as
    /// [`Messages::push_ended`](crate::messages::Messages::push_ended) shows
    /// it, and keep it as [`Shared::notify`] does.
    pub(crate) fn notify_ended(&self, text: String, level: Level) -> Message {
        let message = self.messages.borrow_mut().push_ended(text, level, self.clock.now()).clone();
        self.said(message)
    }

    fn said(&self, message: Message) -> Message {
        let level = message.level;
        crate::logging::lua(level.log_level(), &message.text);
        if level.log_level() <= tracing::Level::INFO {
            self.keep(message.text.clone());
        }
        if !self.screen.attached.get() {
            let _ = writeln!(std::io::stderr().lock(), "{}", message.text);
        }
        self.screen.kernel_live.set(true);
        message
    }

    /// A key that changed the project, gave no message and left the seat in
    /// normal mode gets the words of its step as its report (ADR 0233), and
    /// the log a line at the level `debug` that names the step. A step that
    /// goes on in another mode (insert, grab) is not done. A turn that
    /// changed nothing costs no walk of the project.
    fn report_silent_step(&self) {
        if !self.messages.borrow().key_silent() || self.view_state.borrow().mode() != crate::keymap::Mode::Normal {
            return;
        }
        let (words, label) = {
            let mut session = self.session.borrow_mut();
            if !session.undo_pending() {
                return;
            }
            (session.open_step_title(), session.doc.undo.history.open_step_name())
        };
        let Some(words) = words else { return };
        tracing::debug!(target: "lua", "an action gave no message: {label}");
        self.notify(words, Level::Info);
    }

    /// Show `text` on the command row again when it is the last message,
    /// with no new entry in the list; else give it as [`Shared::notify`]
    /// does. In the piano roll the next key takes it off, as for each message
    /// there.
    pub(crate) fn show_again(&self, text: String, level: Level) {
        let at_key = self.keymap.borrow().seats.in_roll(self.view_state.borrow().seat());
        if self.messages.borrow_mut().show_again(&text, level, self.clock.now(), at_key) {
            self.screen.kernel_live.set(true);
        } else {
            let serial = self.notify(text, level).serial;
            if at_key {
                self.messages.borrow_mut().clear_at_key(serial);
            }
        }
    }
}

functions! {
    /// Give a message: paw keeps it in the list of `:messages`, writes it
    /// to the log, and shows it on the command row until
    /// `paw.opt.message_time` passes. `level` is "info" (the default),
    /// "warn", "error" or "debug". Without a terminal the message also goes
    /// to stderr. With `ended`, the message tells that work in the
    /// background ended: it shows also at the end of a turn with an action
    /// of the user, and stays until the next key. Gives the message as paw
    /// keeps it.
    fn message_push(_, sh, text: String, level: Option<Data<Level>>, ended: Option<bool>) -> Message {
        let level = level.map(|l| l.0).unwrap_or_default();
        Ok(if ended == Some(true) { sh.notify_ended(text, level) } else { sh.notify(text, level) })
    }
    /// The messages that paw keeps, the oldest first: the last 500.
    fn messages(_, sh) -> Vec<Message> { Ok(sh.messages.borrow().list().cloned().collect()) }
    /// The message on the command row now, or nil.
    fn message_shown(_, sh) -> Option<Message> { Ok(sh.messages.borrow().shown().cloned()) }
    /// Take the message off the command row. With `serial`, only when the
    /// message shown is that one. True when one went.
    fn message_clear(_, sh, serial: Option<u64>) -> bool {
        let cleared = sh.messages.borrow_mut().clear(serial);
        if cleared {
            sh.screen.kernel_live.set(true);
        }
        Ok(cleared)
    }
    /// Take the message `serial` off the command row at the next key that
    /// comes, when it is still the one shown: the next key does not wait
    /// for Lua to do it.
    fn message_clear_at_key(_, sh, serial: u64) -> () {
        sh.messages.borrow_mut().clear_at_key(serial);
        Ok(())
    }
    /// A key came that the kernel did not see (`paw.keymap.feed`): the
    /// message that goes at a key leaves the command row. True when one
    /// went.
    fn message_key(_, sh) -> bool {
        Ok(sh.key_came())
    }
    /// Forget the messages that paw keeps, and take the one shown off the
    /// command row. The test runner calls it before each test.
    fn messages_forget(_, sh) -> () {
        sh.messages.borrow_mut().forget();
        sh.screen.kernel_live.set(true);
        Ok(())
    }
    /// Count each error so far as read: the command row stops naming the
    /// last error.
    fn messages_read(_, sh) -> () {
        sh.messages.borrow_mut().read_errors();
        Ok(())
    }
    /// The last error, while the messages were not read since it came and
    /// for a minute at most, or nil.
    fn message_unread_error(_, sh) -> Option<Message> {
        Ok(sh.messages.borrow().unread_error(sh.clock.now()).cloned())
    }
    /// The end of the turn starts (`paw/turn.tl`): in a turn with input of
    /// the user, a message that comes now is a side message. It goes to the
    /// list and the log, and the command row keeps the report of the action
    /// with a count of the side messages. The end of a nested turn (a
    /// handler that waits) leaves the messages of the action to the outer
    /// turn.
    fn message_turn_ends(_, sh) -> () {
        if !sh.nested_turn.get() {
            sh.report_silent_step();
            sh.messages.borrow_mut().turn_ends();
        }
        Ok(())
    }
    /// How long a message stays on the command row, in milliseconds
    /// (`paw.opt.message_time`), a day at most.
    fn message_time(_, sh, ms: f64) -> () {
        let ms = if ms.is_nan() { 0.0 } else { ms.clamp(0.0, 86_400_000.0) };
        sh.messages.borrow_mut().show_for(Duration::from_secs_f64(ms / 1000.0));
        Ok(())
    }
}
