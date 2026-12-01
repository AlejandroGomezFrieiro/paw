//! What paw writes for text that a terminal and paw can count differently:
//! the cursor goes to the next cell after each character that is not ASCII,
//! and a control character is a visible mark that never reaches the
//! terminal.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]

mod pty;
mod sealed;

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::mpsc::{Receiver, channel};

use paw_core::rpc::Connection;
use serde_json::json;

/// The end of a frame: paw ends each one with the end of a synchronized
/// update.
const FRAME_END: &str = "\x1b[?2026l";

/// paw in a pseudo-terminal, with what it wrote there so far.
struct Screen {
    child: Child,
    dir: PathBuf,
    written: Receiver<Vec<u8>>,
    text: String,
    socket: PathBuf,
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Screen {
    fn start(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("paw-ce-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("paw.sock");
        let (master, slave) = pty::pty();
        let mut command = Command::new(env!("CARGO_BIN_EXE_paw"));
        sealed::seal(&mut command, &dir);
        command
            .env("TERM", "xterm-256color")
            .args(["--clean", "--no-plugins", "--audio", "null", "--listen"])
            .arg(&socket);
        pty::run_in(&mut command, &slave);
        let child = command.spawn().expect("starting paw");
        let (send, written) = channel();
        let mut reader = master.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || send.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
            drop(master);
        });
        let mut screen = Self { child, dir, written, text: String::new(), socket };
        screen.wait_for("the first frame", |text| text.contains(FRAME_END));
        screen
    }

    fn connect(&self) -> Connection {
        Connection::unix(&self.socket).expect("paw listens before its first frame")
    }

    fn wait_for(&mut self, what: &str, done: impl Fn(&str) -> bool) {
        while !done(&self.text) {
            let Ok(bytes) = self.written.recv() else {
                panic!("the terminal closed before {what}:\n{:?}", self.text);
            };
            self.text.push_str(&String::from_utf8_lossy(&bytes));
        }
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

/// `text` with the control sequences of the terminal left out.
fn visible(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        if chars.next_if_eq(&'[').is_some() {
            while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {}
        } else {
            chars.next();
        }
    }
    out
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
