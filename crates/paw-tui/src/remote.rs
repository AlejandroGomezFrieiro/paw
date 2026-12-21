//! The subcommands that talk to a running instance and start no kernel:
//! `paw ctl`, `paw attach`, and the join of a project that a running paw
//! has open.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use paw_core::rpc;
use serde_json::Value;

use crate::args::{self, Attach, Connect, Ctl};
use crate::host::{LogStart, capture_output, dirs, home_dir, say};
use crate::panics::give_back_on_panic;
use crate::terminal;

/// Connect to the instance `ctl` and `attach` are pointed at.
pub(crate) fn connect(options: &Connect) -> Result<rpc::Connection> {
    let address = options.connect.clone();
    let mut token = std::env::var("PAW_TOKEN").ok();
    let mut wire = if options.no_tls { rpc::Wire::Plain } else { rpc::Wire::tls(dirs()) };
    let accept_new = options.accept_certificate;
    if let Some(path) = &options.token_file {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading the token in {}", path.display()))?;
        token = Some(text.trim().to_string());
    }
    if let Some(given) = &options.token {
        token = Some(given.clone());
    }
    match address {
        Some(address) => {
            // On the machine the instance runs on, its token is at hand.
            let token = match token {
                Some(token) => token,
                None => std::fs::read_to_string(rpc::token_path(dirs()))
                    .map(|text| text.trim().to_string())
                    .context("--connect needs the token: --token, --token-file or $PAW_TOKEN")?,
            };
            if let rpc::Wire::Tls { accept_new: accept, .. } = &mut wire {
                *accept = accept_new;
            }
            let connection = rpc::Connection::tcp_with(&address, &token, &wire)?;
            if let Some(print) = &connection.trusted_now {
                say(&format!(
                    "{address} is trusted from now on: its certificate is {print} (remembered in {})",
                    rpc::known_file(dirs()).display()
                ));
            }
            Ok(connection)
        }
        None => rpc::Connection::unix(&paw_proto::client_socket(dirs(), options.socket.clone(), paw_socket())?),
    }
}

/// `$PAW_SOCKET`: the socket of the paw that started this program.
fn paw_socket() -> Option<PathBuf> {
    std::env::var_os("PAW_SOCKET").filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// `paw ctl [--json] <method> [params...]`: each parameter is JSON, or a plain
/// string when it does not parse as JSON. With `--json` the answer is one line
/// of JSON on stdout, `{"ok": true, "result": ...}` or `{"ok": false,
/// "error": "..."}` (and the exit status 1), whatever went wrong.
pub(crate) fn ctl(call: Ctl) -> Result<()> {
    if call.method == "list" && call.params.is_empty() && call.connect.socket.is_none() && call.connect.connect.is_none() {
        let live = dirs().live_sockets();
        let text = if live.is_empty() { "no paw runs".to_owned() } else { paw_proto::instances_text(&live) };
        return print_line(&mut std::io::stdout().lock(), &text);
    }
    let outcome = ctl_call(&call);
    let mut out = std::io::stdout().lock();
    if !call.json {
        match outcome? {
            Value::Null => {}
            Value::String(text) => print_line(&mut out, &text)?,
            other => print_line(&mut out, &serde_json::to_string_pretty(&other)?)?,
        }
        return Ok(());
    }
    match outcome {
        Ok(result) => print_line(&mut out, &serde_json::json!({ "ok": true, "result": result }).to_string())?,
        Err(err) => {
            print_line(&mut out, &serde_json::json!({ "ok": false, "error": format!("{err:#}") }).to_string())?;
            std::process::exit(1);
        }
    }
    Ok(())
}

/// Write `text` and a new line to `out`. A reader that closed the pipe
/// (`paw ctl ... | head`) is not an error: the program ends quietly, as
/// other Unix tools do.
fn print_line(out: &mut impl Write, text: &str) -> Result<()> {
    match writeln!(out, "{text}").and_then(|()| out.flush()) {
        Err(err) if err.kind() == ErrorKind::BrokenPipe => Ok(()),
        written => Ok(written?),
    }
}

fn ctl_call(call: &Ctl) -> Result<Value> {
    let mut connection = connect(&call.connect)?;
    let params: Vec<Value> = call
        .params
        .iter()
        .map(|p| serde_json::from_str(p).unwrap_or_else(|_| Value::String(p.clone())))
        .collect();
    connection.call(&call.method, Value::Array(params))
}

/// Where an attached terminal plays the instance's sound.
#[derive(Clone)]
enum Hear {
    Device,
    File(PathBuf),
}

/// Start hearing the instance here, or stop. What went wrong is said on
/// the instance's screen.
fn listen(connection: &mut rpc::Connection, player: &mut Option<paw_listen::Player>, hear: Option<&Hear>) {
    let started = match hear {
        None => {
            *player = None;
            connection.notify("monitor.unlisten", serde_json::json!([])).map(|_| ())
        }
        Some(hear) => (|| {
            let opened = match hear {
                Hear::Device => paw_listen::Player::device()?,
                Hear::File(path) => paw_listen::Player::file(path, 48000)?,
            };
            connection.call("monitor.listen", serde_json::json!([]))?;
            *player = Some(opened);
            Ok(())
        })(),
    };
    if let Err(err) = started {
        let message = format!("cannot play the instance's sound here: {err:#}");
        let _ = connection.notify("eval", serde_json::json!(["paw.notify(..., 'error')", message]));
    }
}

/// `paw attach`: this terminal becomes a terminal of a running instance,
/// which may be on another machine, with a seat of its own there: its own
/// cursor, mode and selection in the one project. `:detach` leaves, and so
/// does the instance ending. With `--listen-audio` it plays what the
/// instance plays (`--listen-audio-to <file.wav>` writes it to a file).
pub(crate) fn attach(options: &Attach) -> Result<()> {
    let hear = match (&options.listen_audio_to, options.listen_audio) {
        (Some(file), _) => Some(Hear::File(file.clone())),
        (None, true) => Some(Hear::Device),
        (None, false) => None,
    };
    let mut connection = connect(&options.connect)?;
    // `~/` in a file that the instance asks for is the home folder of this
    // machine, resolved once here.
    let home = home_dir();
    // What was typed and what the instance sends come in on one channel,
    // so that the loop sleeps until there is one or the other.
    let (incoming, arrived) = std::sync::mpsc::channel();
    let typed = incoming.clone();
    let no_log = capture_output(LogStart::Append);
    let (mut screen, width, height) =
        terminal::Terminal::start(move |event| typed.send(Incoming::Typed(event)).is_ok(), None)?;
    give_back_on_panic();
    let events = std::mem::replace(&mut connection.events, std::sync::mpsc::channel().1);
    // Ends when the connection does (its reader drops the sender) or when
    // this function returns (the channel's receiver is gone).
    std::thread::Builder::new()
        .name("paw-attach".into())
        .spawn(move || {
            for (name, payload) in events {
                if incoming.send(Incoming::Sent(name, payload)).is_err() {
                    return;
                }
            }
            let _ = incoming.send(Incoming::Ended);
        })
        .context("starting the thread that waits for the instance")?;
    connection.call("ui.attach", serde_json::json!([width, height, screen.caps().to_json()]))?;
    if let Some(message) = no_log {
        let _ = connection.notify("eval", serde_json::json!(["paw.notify(..., 'warn')", message]));
    }
    let mut player = None;
    if hear.is_some() {
        listen(&mut connection, &mut player, hear.as_ref());
    }
    let mut grid = paw_core::grid::Grid::new(width, height);
    use paw_core::Frontend;
    // What was typed goes out; what the instance shows comes in.
    for arrival in arrived {
        match arrival {
            Incoming::Typed(event) => {
                connection.notify("ui.input", serde_json::json!([paw_core::remote::input_json(&event)]))?;
            }
            Incoming::Sent(name, payload) => match name.as_str() {
                "ui.grid" => {
                    let cursor = paw_core::remote::apply(&mut grid, &payload)?;
                    fetch_pixels(&mut connection, &grid);
                    // A whole screen (`<C-l>`, or a new size): every cell
                    // is written again, over what else is on the terminal.
                    if payload["full"].as_bool() == Some(true) {
                        screen.repaint();
                    }
                    screen.present(&grid, cursor)?;
                }
                "ui.detached" => return Ok(()),
                "test.panic" => panic!("{}", payload["why"].as_str().unwrap_or("test.panic")),
                // `:upload`: a file on this machine, for the instance.
                "file.wanted" => send_wanted(&mut connection, &payload, home.as_deref()),
                "audio.frame" => {
                    if let Some(player) = &player {
                        let _ = player.push(&payload);
                    }
                }
                // `:listen`: start or stop hearing the instance here.
                "monitor.toggle" => {
                    let wanted = player.is_none().then(|| hear.clone().unwrap_or(Hear::Device));
                    listen(&mut connection, &mut player, wanted.as_ref());
                }
                _ => {}
            },
            // The instance ended, or the connection did.
            Incoming::Ended => return Ok(()),
        }
    }
    Ok(())
}

/// What an attached terminal waits for: a key or the mouse here, an event
/// from the instance, or the end of the connection.
enum Incoming {
    Typed(paw_core::InputEvent),
    Sent(String, Value),
    Ended,
}

/// Ask the instance once for each picture of pixels (`paw.canvas.image`)
/// that the strips name and this side does not keep: the pixels are made
/// there, the drawing names them by key.
fn fetch_pixels(connection: &mut rpc::Connection, grid: &paw_core::grid::Grid) {
    use paw_raster::pixels;
    for surface in &grid.strips {
        for key in pixels::keys_in(&surface.ops) {
            if pixels::get(key).is_none()
                && let Some(pixmap) = connection.call("scene.pixels", serde_json::json!([key])).ok().as_ref().and_then(pixels::from_blob)
            {
                pixels::keep_as(key, pixmap);
            }
        }
    }
}

/// Send the file a `file.wanted` event names, from this machine, and import
/// it; what went wrong is said on the instance's screen. A name that starts
/// with `~/` is in `home`.
fn send_wanted(connection: &mut rpc::Connection, payload: &Value, home: Option<&Path>) {
    let Some(asked) = payload["path"].as_str() else { return };
    let path = match (asked.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(asked),
    };
    let sent = if payload["import"].as_bool().unwrap_or(false) {
        connection.send_and_import(&path)
    } else {
        connection.send_file(&path)
    };
    if let Err(err) = sent {
        let message = format!("could not send {asked}: {err:#}");
        let _ = connection.notify("eval", serde_json::json!(["paw.notify(..., 'error')", message]));
    }
}

/// The file a project path names: a folder's `project.toml`, or itself.
fn project_file_of(path: &std::path::Path) -> Option<PathBuf> {
    let path = if path.is_dir() {
        path.join("project.toml")
    } else {
        path.to_path_buf()
    };
    path.canonicalize().ok()
}

/// The socket of the paw on this machine that has this project open.
fn running_has(project: &std::path::Path) -> Option<PathBuf> {
    let wanted = project_file_of(project)?;
    dirs().live_sockets().into_iter().map(|socket| socket.path).find(|socket| {
        let Ok(mut connection) = rpc::Connection::unix(socket) else { return false };
        let Ok(Value::String(open)) = connection.call("eval", serde_json::json!(["return paw.api.project_get().path"])) else {
            return false;
        };
        project_file_of(std::path::Path::new(&open)).is_some_and(|open| open == wanted)
    })
}

/// A project that a running paw has open: this terminal joins it as a
/// new seat, so that two people edit the one project, not two copies.
pub(crate) fn join_running(args: &args::Run, scripted: bool) -> Result<bool> {
    if !scripted
        && !args.headless
        && args.listen.is_none()
        && let Some(project) = &args.project
        && let Some(socket) = running_has(project)
    {
        say(&format!("{} is open in a running paw: joining it as a new seat (`:detach` leaves)", project.display()));
        let mut options = Attach::default();
        options.connect.socket = Some(socket);
        let result = attach(&options);
        terminal::restore();
        result?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::print_line;

    /// A reader of the standard output that closed the pipe.
    struct Closed;

    impl std::io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn an_answer_to_a_reader_that_closed_the_pipe_ends_quietly() {
        assert!(print_line(&mut Closed, "2").is_ok(), "a closed pipe is not an error");
        let mut kept = Vec::new();
        print_line(&mut kept, "2").expect("an open pipe");
        assert_eq!(kept, b"2\n", "the answer and a new line");
    }
}
