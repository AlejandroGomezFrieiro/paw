//! What paw writes for text that a terminal and paw can count differently:
//! the cursor goes to the next cell after each character that is not ASCII,
//! and a control character is a visible mark that never reaches the
//! terminal.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]

use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::Receiver;

use paw_core::rpc::Connection;
use paw_test_support::pty;
use paw_test_support::terminal::{read_in_background, visible, wait_for};
use paw_test_support::{Scratch, scratch, sealed_command};
use serde_json::json;

/// The end of a frame: paw ends each one with the end of a synchronized
/// update.
const FRAME_END: &str = "\x1b[?2026l";

/// paw in a pseudo-terminal, with what it wrote there so far.
struct Screen {
    child: Child,
    _dir: Scratch,
    written: Receiver<Vec<u8>>,
    text: String,
    socket: PathBuf,
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Screen {
    fn start(name: &str) -> Self {
        let dir = scratch(&format!("ce-{name}"));
        let socket = dir.join("paw.sock");
        let (master, slave) = pty::pty();
        let mut command = sealed_command(env!("CARGO_BIN_EXE_paw"), &dir);
        command
            .env("TERM", "xterm-256color")
            .args(["--clean", "--no-plugins", "--audio", "null", "--listen"])
            .arg(&socket);
        pty::run_in(&mut command, &slave);
        let child = command.spawn().expect("starting paw");
        let written = read_in_background(master);
        let mut screen = Self { child, _dir: dir, written, text: String::new(), socket };
        screen.wait_for("the first frame", |text| text.contains(FRAME_END));
        screen
    }

    fn connect(&self) -> Connection {
        Connection::unix(&self.socket).expect("paw listens before its first frame")
    }

    fn wait_for(&mut self, what: &str, done: impl Fn(&str) -> bool) {
        wait_for(&self.written, &mut self.text, what, done);
    }

    /// Name a part `name` (a Lua string literal) and read what paw writes
    /// until the frame that shows the mark on the message line.
    fn name_a_part(&mut self, name: &str) -> String {
        let before = self.text.len();
        let code = format!("paw.add_part({{ name = {name} }}) paw.notify('mark-done')");
        self.connect().call("eval", json!([code])).unwrap();
        self.wait_for("the mark", |text| visible(&text[before..]).contains("mark-done"));
        self.text[before..].to_string()
    }
}

#[test]
fn the_cursor_moves_after_a_cell_that_is_not_ascii_and_zero_width_characters_are_not_sent() {
    let mut screen = Screen::start("width");
    // A heart with a variation selector and a combining accent, then ASCII.
    let written = screen.name_a_part(r#""x\226\157\164\239\184\143e\204\129qy""#);
    let heart = written.find('\u{2764}').expect("the heart is written");
    let rest = &written[heart + '\u{2764}'.len_utf8()..];
    assert!(rest.starts_with("\x1b["), "the cursor moves after the heart:\n{rest:?}");
    let sequence = &rest[..2 + rest[2..].find(|c: char| ('@'..='~').contains(&c)).unwrap() + 1];
    assert!(sequence.ends_with('H'), "to a cell by its place: {sequence:?}");
    assert!(!written.contains('\u{fe0f}') && !written.contains('\u{301}'), "no zero-width character is sent");
}

#[test]
fn a_name_with_control_characters_shows_marks_and_sends_no_control_sequence() {
    let mut screen = Screen::start("control");
    let written = screen.name_a_part(r#""a\t\27[2Jb\127\194\133c""#);
    assert!(!written.contains("\x1b[2J"), "the clear sequence of the name does not reach the terminal:\n{written:?}");
    assert!(!written.contains(['\t', '\x7f', '\u{85}']), "no control character is sent");
    assert!(visible(&written).contains("a\u{2409}\u{241b}[2Jb\u{2421}\u{fffd}c"), "marks show:\n{}", visible(&written));
}
