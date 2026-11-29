//! ffmpeg as a helper process, with the feature `native`.

use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader as AsyncBufReader};

/// What a user does when ffmpeg cannot be run.
const INSTALL: &str = ": install it or set paw.opt.ffmpeg to where it is";

/// The encoders each ffmpeg that was asked has, remembered: asking costs a
/// process. Only answers are kept, so that installing ffmpeg is noticed.
static ENCODERS: Mutex<Option<HashMap<String, HashSet<String>>>> = Mutex::new(None);

pub(super) fn encoders(program: &str) -> Result<HashSet<String>, String> {
    let mut known = ENCODERS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(set) = known.get_or_insert_default().get(program) {
        return Ok(set.clone());
    }
    // A short blocking probe, cached after the first answer: kept as a plain process.
    let out = Command::new(program)
        .args(["-hide_banner", "-encoders"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("ffmpeg could not be run ({program}: {e}){INSTALL}"))?;
    if !out.status.success() {
        return Err(format!("ffmpeg could not be run ({program} failed){INSTALL}"));
    }
    let set: HashSet<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1).map(str::to_owned))
        .collect();
    known
        .get_or_insert_default()
        .insert(program.to_owned(), set.clone());
    Ok(set)
}

/// What the encoder's task tells the render's thread.
enum Event {
    /// How far the encode is, 0 to 1.
    Progress(f64),
    /// The encode ended: ffmpeg's exit, or why it could not run.
    Done(Result<()>),
}

/// ffmpeg's run, as the task on the kernel's I/O runtime does it.
async fn encode(
    mut command: tokio::process::Command,
    program: String,
    seconds: f64,
    events: &Sender<Event>,
    mut cancel: tokio::sync::oneshot::Receiver<()>,
) -> Result<()> {
    let mut child = command
        .spawn()
        .with_context(|| format!("starting {program}"))?;
    let stdout = child.stdout.take().context("ffmpeg's output")?;
    let mut stderr = child.stderr.take().context("ffmpeg's errors")?;
    let reading = async {
        let mut lines = AsyncBufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            // `out_time_ms` is, in spite of its name, in microseconds.
            let micros = line
                .strip_prefix("out_time_us=")
                .or_else(|| line.strip_prefix("out_time_ms="))
                .and_then(|v| v.trim().parse::<f64>().ok());
            if let Some(micros) = micros {
                let done = (micros / 1e6 / seconds.max(1e-9)).clamp(0.0, 1.0);
                if events.send(Event::Progress(done)).is_err() {
                    break;
                }
            }
        }
    };
    let errors = async {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text).await;
        text
    };
    let both = async { tokio::join!(reading, errors).1 };
    let text = tokio::select! {
        text = both => text,
        _ = &mut cancel => {
            let _ = child.kill().await;
            bail!("the render was cancelled");
        }
    };
    let status = child.wait().await?;
    if !status.success() {
        let why = text.lines().rev().find(|l| !l.trim().is_empty());
        return Err(anyhow!(
            "ffmpeg failed: {}",
            why.unwrap_or("it gave no reason")
        ));
    }
    Ok(())
}

/// Run the encode and wait for it, reporting how far it is (0 to 1) to
/// `progress` and giving up, with ffmpeg stopped, when `cancelled` says so.
/// ffmpeg runs as a task on the kernel's I/O runtime; this thread, the
/// render's, takes its reports and sends the cancel.
pub(super) fn run(
    program: &str,
    args: &[String],
    seconds: f64,
    progress: &dyn Fn(f64),
    cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // As with any helper: not to outlive the program.
    #[cfg(target_os = "linux")]
    // SAFETY: the closure runs between fork and exec and calls only `prctl` (through rustix), which is
    // async-signal-safe; it takes no lock and does not allocate.
    unsafe {
        command.pre_exec(|| {
            let _ = rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::TERM));
            Ok(())
        });
    }
    let (events, reports) = channel();
    let (stop, cancel) = tokio::sync::oneshot::channel();
    let program = program.to_owned();
    crate::io_runtime::handle()?.spawn(async move {
        let result = encode(command, program, seconds, &events, cancel).await;
        let _ = events.send(Event::Done(result));
    });
    let mut stop = Some(stop);
    loop {
        if cancelled() {
            // The task kills ffmpeg and answers with the cancel.
            if let Some(stop) = stop.take() {
                let _ = stop.send(());
            }
        }
        match reports.recv_timeout(Duration::from_millis(50)) {
            Ok(Event::Progress(done)) => progress(done),
            Ok(Event::Done(result)) => return result,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => bail!("ffmpeg's task ended"),
        }
    }
}
