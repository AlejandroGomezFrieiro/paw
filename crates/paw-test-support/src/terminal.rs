//! What a test reads from the pseudo-terminal of a paw.

use std::fs::File;
use std::io::Read;
use std::sync::mpsc::{Receiver, channel};

/// `text` with the escape sequences of the terminal left out: what the
/// cells show, in the order that they were written.
pub fn visible(text: &str) -> String {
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

/// Read what paw writes on `master` at once, so that it never waits on a
/// full terminal. The reader ends, and drops `master`, when the terminal
/// closes.
pub fn read_in_background(mut master: File) -> Receiver<Vec<u8>> {
    let (send, written) = channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = master.read(&mut buf) {
            if n == 0 || send.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    written
}

/// Append what paw writes to `text` until `done` holds of all of it. The
/// stall guard of the test runner ends a wait that never ends.
pub fn wait_for(written: &Receiver<Vec<u8>>, text: &mut String, what: &str, done: impl Fn(&str) -> bool) {
    while !done(text) {
        let Ok(bytes) = written.recv() else {
            panic!("the terminal closed before {what}:\n{text:?}");
        };
        text.push_str(&String::from_utf8_lossy(&bytes));
    }
}
