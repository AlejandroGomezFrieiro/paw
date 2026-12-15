//! A second `paw` started on a project that a running paw has open joins it
//! as a new seat, in a terminal of its own (a pty here), and coming back to
//! that terminal (mode 1004) acts on changes made meanwhile to the
//! project's files.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use paw_core::rpc::Connection;
use paw_test_support::pty;
use paw_test_support::terminal::{read_in_background, wait_for as shown};
use paw_test_support::{scratch, sealed_command};
use serde_json::{Value, json};

/// The processes of a test, ended when it is.
struct Running(Vec<Child>);

impl Drop for Running {
    fn drop(&mut self) {
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// `paw` with everything it keeps in `dir`: never the owner's folders.
fn paw(dir: &Path) -> Command {
    let mut command = sealed_command(env!("CARGO_BIN_EXE_paw"), dir);
    command.env("TERM", "xterm-256color");
    command.env_remove("PAW_TOKEN");
    command
}

/// Ask the running paw until `check` holds of the answer to `code`. The
/// running paw waits a turn of its loop between two questions. The stall
/// guard of the test runner ends a wait that never ends.
fn wait_for(c: &mut Connection, what: &str, code: &str, check: impl Fn(&Value) -> bool) -> Value {
    loop {
        let got = c.call("eval", json!([code])).unwrap_or_else(|err| panic!("{what}: {err}"));
        if check(&got) {
            return got;
        }
        c.call("eval", json!(["paw.api.wait(20)"])).expect("the running paw waits");
    }
}

#[test]
fn a_second_paw_on_an_open_project_joins_it_as_a_seat_and_acts_on_changes_when_its_terminal_gets_the_focus() {
    let dir = scratch("jn-seat");
    let socket = dir.join("paw.sock");
    let mut headless = paw(&dir)
        .args(["--headless", "--clean", "--no-plugins", "--audio", "null", "--listen"])
        .arg(&socket)
        .args(["--listen-tcp", "127.0.0.1:0", "--token-file"])
        .arg(dir.join("token"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("starting paw");
    let stderr = headless.stderr.take().unwrap();
    let mut running = Running(vec![headless]);
    let listening = BufReader::new(stderr).lines().map_while(Result::ok).any(|line| line.contains("listening on"));
    assert!(listening, "the running paw says when it listens on the network, after the socket");
    let mut c = Connection::unix(&socket).unwrap();
    let song = dir.join("song");
    c.call(
        "eval",
        json!(["paw.add_part({ name = 'Bass' }); paw.project.save(...)", song.to_string_lossy()]),
    )
    .unwrap();
    let seats = |c: &mut Connection| c.call("eval", json!(["return #paw.seats.list()"])).unwrap();
    let before = seats(&mut c).as_u64().unwrap();

    // `paw song` in a terminal of its own.
    let (mut master, slave) = pty::pty();
    let mut joiner = paw(&dir);
    joiner.args(["--clean", "--no-plugins"]).arg(&song);
    pty::run_in(&mut joiner, &slave);
    running.0.push(joiner.spawn().expect("starting the second paw"));
    // What it writes is read, so that it never waits on a full pty.
    let shown = Arc::new(Mutex::new(Vec::new()));
    let mut reader = master.try_clone().unwrap();
    let into = shown.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            into.lock().unwrap().extend_from_slice(&buf[..n]);
        }
    });
    // SAFETY: `master` is open, so `dup` gives a new descriptor that nothing else owns.
    let _keep = unsafe { OwnedFd::from_raw_fd(libc::dup(master.as_raw_fd())) };

    wait_for(&mut c, "a seat for the second terminal", "return #paw.seats.list()", |v| {
        v.as_u64().is_some_and(|n| n > before)
    });
    let text = String::from_utf8_lossy(&shown.lock().unwrap()).into_owned();
    assert!(text.contains("joining it as a new seat"), "it says that it joins: {text}");
    assert_eq!(
        c.call("eval", json!(["return paw.api.project_get('path')"])).unwrap(),
        json!(song.join("project.toml").to_string_lossy()),
        "one project, not a second copy"
    );

    // Keys typed in the second terminal edit the one project.
    master.write_all(b":part.add\r").unwrap();
    wait_for(&mut c, "the part typed in the second terminal", "return #paw.parts()", |v| *v == json!(2));

    // A change to a file of the project, made outside paw.
    let file = song.join("parts/Bass/devices.chain");
    let text = std::fs::read_to_string(&file).unwrap();
    let at = text.find("strip #").unwrap();
    let end = at + text[at..].find('\n').unwrap();
    std::fs::write(dir.join("part.swp"), format!("{} gain=-12dB{}", &text[..end], &text[end..])).unwrap();
    std::fs::rename(dir.join("part.swp"), &file).unwrap();
    wait_for(&mut c, "the change seen", "return #paw.api.project_changed_files()", |v| *v == json!(1));
    let read = "return paw.part('Bass').volume == -12";
    assert_eq!(c.call("eval", json!([read])).unwrap(), json!(false), "nothing read before coming back");

    // Coming back to the terminal asks at once: `y` answers, it does not
    // only bring the question up.
    master.write_all(b"\x1b[I").unwrap();
    wait_for(&mut c, "the question", "return paw.external.asking()", |v| *v == json!(true));
    master.write_all(b"y").unwrap();
    wait_for(&mut c, "the file read again", read, |v| *v == json!(true));
    assert_eq!(
        c.call("eval", json!(["return #paw.api.project_changed_files()"])).unwrap(),
        json!(0),
        "acted on"
    );
}

/// paw started in a terminal draws its first frame at once, not when the
/// first message or timer comes (the first timer is a second away).
#[test]
fn the_first_frame_is_drawn_before_anything_else_arrives() {
    let dir = scratch("jn-first");
    let socket = dir.join("paw.sock");
    let (master, slave) = pty::pty();
    let mut command = paw(&dir);
    command.args(["--clean", "--no-plugins", "--audio", "null", "--listen"]).arg(&socket);
    pty::run_in(&mut command, &slave);
    let _running = Running(vec![command.spawn().expect("starting paw")]);
    // The loop draws after the socket listens: a frame on the screen is
    // drawn before the first message.
    let written = read_in_background(master);
    shown(&written, &mut String::new(), "the first frame", |text| text.contains("NORMAL"));
    let mut c = Connection::unix(&socket).unwrap();
    // This call is the first message: a frame drawn because of it comes
    // after its answer.
    let full = c.call("eval", json!(["return paw.api.ui_frames().full"])).unwrap();
    assert!(full.as_u64().is_some_and(|n| n >= 1), "the first frame is drawn before the first message: {full}");
}

/// A paste and an undo each send one frame to the terminal, and nothing
/// follows it. The new reading of the harmony that the edit makes comes
/// 30 ms later and must not ask for a frame that shows nothing of it.
#[test]
fn a_paste_and_an_undo_each_send_one_frame() {
    let dir = scratch("jn-frames");
    let socket = dir.join("paw.sock");
    let (master, slave) = pty::pty();
    let mut command = paw(&dir);
    command.args(["--clean", "--no-plugins", "--audio", "step", "--clock", "manual", "--listen"]).arg(&socket);
    pty::run_in(&mut command, &slave);
    let _running = Running(vec![command.spawn().expect("starting paw")]);
    let mut typed = master.try_clone().unwrap();
    let written = read_in_background(master);
    shown(&written, &mut String::new(), "the first frame", |text| text.contains("NORMAL"));
    let mut c = Connection::unix(&socket).unwrap();
    let song = "paw.add_part({ name = 'Lead' }):add_clip({ start = 0, length = 4 })
        paw.harmony.provide('count', function()
            return { { at = 0, length = 4, root = #paw.parts(), quality = 'maj' } }, {}
        end, 100)";
    c.call("eval", json!([song])).unwrap();
    let sent = |c: &mut Connection| {
        let frames = c.call("eval", json!(["local f = paw.api.ui_frames() return f.full + f.live + f.moved"])).unwrap();
        frames.as_u64().unwrap()
    };
    let settle = |c: &mut Connection| {
        for _ in 0..20 {
            c.call("eval", json!(["paw.api.wait(10)"])).unwrap();
        }
    };
    let parts = |c: &mut Connection| c.call("eval", json!(["return #paw.parts()"])).unwrap().as_u64().unwrap();
    settle(&mut c);
    typed.write_all(b"yy").unwrap();
    settle(&mut c);
    for (keys, parts_after) in [(b"p", 2), (b"u", 1)] {
        let before = sent(&mut c);
        typed.write_all(keys).unwrap();
        while parts(&mut c) != parts_after {
            c.call("eval", json!(["paw.api.wait(1)"])).unwrap();
        }
        settle(&mut c);
        assert_eq!(sent(&mut c) - before, 1, "{}: one frame", String::from_utf8_lossy(keys));
    }
}
