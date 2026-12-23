//! The DAW's side: the factory that starts a helper and makes the stand-in.

use std::os::fd::{AsRawFd, BorrowedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use paw_engine::device::{
    Category, DeviceFactory, DeviceInfo, HiddenParams, Instance, LoadCause, LoadFailure, LoadStep, Ports, Rest, Spawner,
    StartTest, Starting,
};
use rustix::process::Signal;
use super::*;
use super::shm::*;
use super::wire::*;
use super::device::*;
use super::controller::*;
use super::watch::*;

/// Makes a plugin in a helper process.
#[derive(Clone)]
pub(super) struct RemoteFactory {
    pub(super) info: DeviceInfo,
    /// How to start the helper, where it is not the plugins' one.
    pub(super) argv: Option<Vec<String>>,
    pub(super) env: Vec<(String, String)>,
    /// Where the plugin is, for the helper of a plugin. `None` for a
    /// device that the helper makes from its kind alone (a Lua device).
    pub(super) source: Option<crate::PluginSource>,
}

/// The methods by which the stand-in asks the helper for a parameter's
/// text and value (see [`Controller::value_text`]).
pub(super) const PARAM_TEXT: &str = "paw.param.text";
pub(super) const PARAM_VALUE: &str = "paw.param.value";

/// Why a helper gave no answer: whether it timed out, and the error.
pub(super) fn silence(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
    )
}

/// The longest line of a helper's output that the log takes whole. A
/// longer one goes in pieces of this size, so that a plugin that never
/// ends a line cannot make the reader's buffer grow without limit.
const OUTPUT_LINE: u64 = 4096;

/// Give each line that a helper prints to `log`, without its end. A piece
/// of a line that is too long ends with ` [cut]`. It returns when the
/// helper and its children close the pipe.
fn forward_output(printed: impl std::io::Read, mut log: impl FnMut(&str)) {
    use std::io::{BufRead, Read};
    let mut printed = std::io::BufReader::new(printed);
    let mut line = Vec::new();
    loop {
        line.clear();
        match printed.by_ref().take(OUTPUT_LINE).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let full = u64::try_from(line.len()) == Ok(OUTPUT_LINE) && !line.ends_with(b"\n");
        let cut = if full { " [cut]" } else { "" };
        let text = String::from_utf8_lossy(&line);
        log(&format!("{}{cut}", text.trim_end_matches(['\r', '\n'])));
    }
}

impl RemoteFactory {
    /// Start the helper, which makes the plugin. Its first word, read with
    /// [`made`](Self::made), says whether that worked. With `hang` (for a
    /// test), the helper waits until it is ended before it makes the plugin.
    fn spawn(&self, sample_rate: f32, max_block: usize, hang: bool) -> Result<(RemoteController, UnixStream)> {
        let argv = match &self.argv {
            Some(argv) => argv,
            None => host_command().context("plugins are hosted in-process here")?,
        };
        let shm = Shm::create(max_block)?;
        let (ours, theirs) = UnixStream::pair()?;
        let (sock_fd, shm_fd): (RawFd, RawFd) = (theirs.as_raw_fd(), shm.fd.as_raw_fd());
        let mut command = Command::new(&argv[0]);
        command
            .args(&argv[1..])
            .arg(&self.info.kind)
            .arg(sock_fd.to_string())
            .arg(shm_fd.to_string())
            .arg(sample_rate.to_string())
            .arg(max_block.to_string())
            .arg(HelperTest { blocks_hang: kind_test(&self.info.kind).hang, start_hangs: hang }.word())
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null());
        // What the plugin prints goes through a pipe to the log, never to
        // the terminal that paw draws on.
        let (output, printed) = std::io::pipe()?;
        command.stdout(printed.try_clone()?).stderr(printed);
        if let Some(libs) = crate::attach::env() {
            command.env(crate::attach::ATTACH_ENV, libs);
        }
        if let Some(source) = &self.source {
            command.arg(serde_json::to_string(source).context("writing where the plugin is")?);
        }
        // SAFETY: the closure runs in the child between fork and exec, where
        // only async-signal-safe calls may be made. Each call below is one
        // syscall that allocates nothing and takes no lock; errors are
        // ignored, as `Errno` is a plain number. The two descriptors stay
        // open in this process until the child is spawned.
        unsafe {
            command.pre_exec(move || {
                use rustix::io::{FdFlags, fcntl_setfd};
                use rustix::process::{set_parent_process_death_signal, setpgid};
                // The helper is handed the socket and the memory, and is
                // told to finish if this program ends first.
                let _ = fcntl_setfd(BorrowedFd::borrow_raw(sock_fd), FdFlags::empty());
                let _ = fcntl_setfd(BorrowedFd::borrow_raw(shm_fd), FdFlags::empty());
                let _ = set_parent_process_death_signal(Some(Signal::TERM));
                // A group of its own, so that what the plugin starts in
                // turn (a bridge to Wine) can be ended along with it.
                let _ = setpgid(None, None);
                Ok(())
            });
        }
        let mut child = command
            .spawn()
            .with_context(|| format!("starting the helper for {}", self.info.name))?;
        // The write ends are the helper's now: the reader sees the end of
        // the pipe when the helper and its children end.
        drop(command);
        drop(theirs);
        let name = self.info.name.clone();
        let reader = std::thread::Builder::new()
            .name("paw-plugin-out".into())
            .spawn(move || forward_output(output, |line| tracing::info!(target: "plugin", "{name}: {line}")));
        if let Err(err) = reader {
            // A helper with no reader would stop when the pipe is full.
            let _ = child.kill();
            let _ = child.wait();
            return Err(err).context("starting the thread that reads what the helper prints");
        }

        let link = Arc::new(Link {
            shm,
            dead: AtomicBool::new(false),
            late: AtomicU32::new(0),
            late_ns: AtomicU64::new(0),
            answered: AtomicU32::new(0),
            wake: AtomicBool::new(false),
        });
        let controller = RemoteController {
            name: self.info.name.clone(),
            kind: self.info.kind.clone(),
            link,
            stream: ours.try_clone()?,
            child,
            params: Vec::new(),
            values: Vec::new(),
            has_editor: false,
            follows_state: false,
            question_holds_audio: false,
            ports: Ports::default(),
            hidden: HiddenParams::default(),
            pending: Vec::new(),
            ended: None,
            late_seen: 0,
            answered_seen: 0,
            stall: None,
            reread: None,
            engine: None,
            owed: 0,
        };
        Ok((controller, ours))
    }

    /// The failure of a plugin whose file is gone, which no helper can
    /// make.
    fn not_there(&self) -> Option<LoadFailure> {
        let source = self.source.as_ref().filter(|source| !source.is_there())?;
        Some(LoadFailure { cause: LoadCause::NotFound, words: format!("its file is not there: {source}") })
    }

    /// The device and its controller, from the helper's first word.
    fn made(&self, mut controller: RemoteController, hello: Hello) -> Instance {
        controller.params = hello.params;
        controller.values = hello.values;
        controller.values.resize(controller.params.len(), 0.0);
        controller.has_editor = hello.has_editor;
        controller.follows_state = hello.follows_state;
        controller.question_holds_audio = hello.question_holds_audio;
        controller.ports = Ports {
            sidechain: hello.sidechain,
            outputs: hello.outputs,
        };
        controller.hidden = hello.hidden;
        Instance {
            device: Box::new(RemoteDevice {
                link: controller.link.clone(),
                instrument: self.info.category == Category::Instrument,
                seq: 0,
                outstanding: false,
                turn: controller.link.shm.turn(),
                moves: Vec::with_capacity(PARAMS),
            messages: Vec::with_capacity(MESSAGES),
                pending: Pending::new(),
                told_priority: false,
                rest: Rest::default(),
                offline_limit: kind_test(&self.info.kind).deadline.unwrap_or(if self.argv.is_some() {
                    STALL_LIMIT
                } else {
                    OFFLINE_LIMIT
                }),
            }),
            controller: Some(Box::new(controller)),
        }
    }
}

/// A plugin being made in its helper while a thread of ours waits for it.
struct RemoteStarting {
    factory: RemoteFactory,
    controller: Option<RemoteController>,
    /// The plugin made (the helper's first word), its state loaded, or why not.
    answer: std::sync::mpsc::Receiver<Result<Hello, HelperError>>,
    /// The answer that [`Starting::wait`] took from `answer`, for the next poll.
    heard: Option<Result<Hello, HelperError>>,
}

/// The cause of a load whose helper gave `why`, and ended with `status`
/// when it has ended. How the process ended says more than the silence or
/// the broken socket that the wait saw.
fn cause_of(why: &HelperError, status: Option<std::process::ExitStatus>) -> LoadCause {
    use std::os::unix::process::ExitStatusExt;
    match (why, status) {
        (HelperError::Idle(step, _) | HelperError::TooLong(step, _), _) => LoadCause::Hung { step: *step },
        (HelperError::Refused(words), _) => LoadCause::Refused { words: words.clone() },
        (_, Some(status)) => LoadCause::Crashed { signal: status.signal(), code: status.code() },
        (other, None) => LoadCause::Broken { words: other.to_string() },
    }
}

/// What the job that waits for the helper gives when it ends with no answer.
/// End the helper of a load that failed, and say why, with the cause
/// from the wait and from the end of the process.
fn failed_load(mut controller: RemoteController, heard: HelperError) -> LoadFailure {
    let why = match heard {
        HelperError::Refused(reason) => {
            controller.end(HelperError::Refused(reason.clone()));
            let cause = LoadCause::Refused { words: reason.clone() };
            return LoadFailure { cause, words: reason };
        }
        other => controller.why_after(other),
    };
    let cause = cause_of(&why, controller.exit_status());
    controller.end(why.clone());
    LoadFailure { cause, words: why.to_string() }
}

fn no_answer() -> Result<Hello, HelperError> {
    Err(HelperError::Broken("the thread waiting for it ended".into()))
}

impl Starting for RemoteStarting {
    fn poll(&mut self) -> Option<Result<Instance, LoadFailure>> {
        let heard = match self.heard.take() {
            Some(heard) => heard,
            None => match self.answer.try_recv() {
                Ok(heard) => heard,
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => no_answer(),
            },
        };
        let controller = self.controller.take()?;
        Some(match heard {
            Ok(hello) => Ok(self.factory.made(controller, hello)),
            Err(why) => Err(failed_load(controller, why)),
        })
    }

    fn wait(&mut self, limit: Duration) -> bool {
        if self.heard.is_none() {
            self.heard = match self.answer.recv_timeout(limit) {
                Ok(heard) => Some(heard),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some(no_answer()),
            };
        }
        self.heard.is_some()
    }
}

/// Wait, as a job of the kernel, for the helper to make the plugin, and
/// load `state` into it. The answer is sent before the job ends, so the
/// turn that the end wakes finds it.
fn wait_for_helper(
    mut stream: UnixStream,
    state: Option<Vec<u8>>,
    idle_limit: Duration,
    progress: &dyn Progress,
    tell: std::sync::mpsc::Sender<Result<Hello, HelperError>>,
) {
    let started = std::time::Instant::now();
    let mut watch = LoadWatch::new(idle_limit, LOAD_CEILING);
    let heard = (|| {
        let mut hello = match receive_watched(&mut stream, &mut watch, progress, started)? {
            Ok(answer) => serde_json::from_slice::<Hello>(&answer).map_err(|err| {
                HelperError::Broken(format!("its first word made no sense: {err}"))
            })?,
            Err(reason) => return Err(HelperError::Refused(reason)),
        };
        let Some(state) = state else {
            return Ok(hello);
        };
        watch.begin(LoadStep::State, started.elapsed());
        send(&mut stream, &Request::LoadState(&state)).map_err(|err| HelperError::Broken(err.to_string()))?;
        if let Err(reason) = receive_watched(&mut stream, &mut watch, progress, started)? {
            return Err(HelperError::Refused(format!("could not restore its state: {reason}")));
        }
        let _ = stream.set_read_timeout(Some(QUICK_LIMIT));
        if let Ok(Ok(answer)) =
            send(&mut stream, &Request::Values).and_then(|_| receive(&mut stream))
            && let Some(values) = read_values(&answer)
        {
            hello.values = values.into_iter().map(|v| v.unwrap_or(0.0)).collect();
        }
        Ok(hello)
    })();
    let _ = tell.send(heard);
}

/// The next answer of a helper that loads. The wait polls the socket for a
/// short time, and between two polls gives the counts of the helper to the
/// watch, which ends the wait when the load makes no progress or takes too
/// long.
fn receive_watched(
    stream: &mut UnixStream,
    watch: &mut LoadWatch,
    progress: &dyn Progress,
    started: std::time::Instant,
) -> Result<Result<Vec<u8>, String>, HelperError> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let broken = |err: std::io::Error| HelperError::Broken(err.to_string());
    loop {
        let wait = watch.poll_time();
        let timeout = Timespec { tv_sec: i64::try_from(wait.as_secs()).unwrap_or(i64::MAX), tv_nsec: i64::from(wait.subsec_nanos()) };
        let mut fds = [PollFd::new(&*stream, PollFlags::IN)];
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(rustix::io::Errno::INTR) => {}
            Ok(_) => {
                stream.set_read_timeout(Some(QUICK_LIMIT.max(wait))).map_err(broken)?;
                return receive(stream).map_err(|err| HelperError::Broken(err.to_string()));
            }
            Err(err) => return Err(broken(err.into())),
        }
        let counts = progress.counts();
        if counts.is_none() {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| {
                tracing::warn!("the system gives no processor time of a plugin helper: a load stops on the time since its last answer");
            });
        }
        match watch.sample(started.elapsed(), counts) {
            Verdict::Wait => {}
            Verdict::Hung { step } => return Err(HelperError::Idle(step, watch.idle_limit())),
            Verdict::TooLong { step } => return Err(HelperError::TooLong(step, LOAD_CEILING)),
        }
    }
}

impl DeviceFactory for RemoteFactory {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    /// Make the plugin and wait for it here, with the same limit of
    /// progress as a load apart. A failure is a [`LoadFailure`], with its
    /// cause.
    fn create(&self, sample_rate: f32, max_block: usize) -> Result<Instance> {
        if let Some(failure) = self.not_there() {
            return Err(failure.into());
        }
        let (controller, ours) = self.spawn(sample_rate, max_block, false)?;
        let (tell, answer) = std::sync::mpsc::channel();
        wait_for_helper(ours, None, IDLE_LIMIT, &HelperProgress::of(controller.pid()), tell);
        match answer.recv().unwrap_or_else(|_| no_answer()) {
            Ok(hello) => Ok(self.made(controller, hello)),
            Err(why) => Err(failed_load(controller, why).into()),
        }
    }

    fn starts_apart(&self) -> bool {
        true
    }

    fn start(
        &self,
        sample_rate: f32,
        max_block: usize,
        state: Option<Vec<u8>>,
        test: StartTest,
        jobs: &dyn Spawner,
    ) -> Option<Box<dyn Starting>> {
        let factory = self.clone();
        let (tell, answer) = std::sync::mpsc::channel();
        let limit = test.deadline.unwrap_or(IDLE_LIMIT);
        let failed = |failure: LoadFailure| -> Option<Box<dyn Starting>> {
            jobs.wake();
            Some(Box::new(Failed(Some(failure))))
        };
        if let Some(failure) = self.not_there() {
            return failed(failure);
        }
        let controller = match self.spawn(sample_rate, max_block, test.hang) {
            Ok((controller, ours)) => {
                let group = HelperProgress::of(controller.pid());
                let wait = Box::new(move || wait_for_helper(ours, state, limit, &group, tell));
                if let Err(err) = jobs.spawn("plugin-start", wait) {
                    return failed(LoadFailure::broken(format!("the wait for its helper could not start: {err}")));
                }
                controller
            }
            Err(err) => return failed(LoadFailure::broken(format!("{err:#}"))),
        };
        Some(Box::new(RemoteStarting {
            factory,
            controller: Some(controller),
            answer,
            heard: None,
        }))
    }
}

/// A start that failed before it began.
struct Failed(Option<LoadFailure>);

impl Starting for Failed {
    fn poll(&mut self) -> Option<Result<Instance, LoadFailure>> {
        self.0.take().map(Err)
    }

    fn wait(&mut self, _limit: Duration) -> bool {
        self.0.is_some()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_that_is_gone_before_its_first_word_is_an_answer() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(theirs);
        let (tell, answer) = std::sync::mpsc::channel();
        wait_for_helper(ours, None, IDLE_LIMIT, &HelperProgress::of(0), tell);
        assert!(answer.try_recv().unwrap().is_err(), "a helper that is gone is an answer");
    }

    #[test]
    fn a_failed_load_names_its_cause_from_the_wait_and_the_end_of_the_process() {
        use std::os::unix::process::ExitStatusExt;
        use std::process::ExitStatus;
        let second = Duration::from_secs(1);
        let rows = [
            (HelperError::Idle(LoadStep::State, second), None, LoadCause::Hung { step: LoadStep::State }),
            (HelperError::TooLong(LoadStep::Make, second), None, LoadCause::Hung { step: LoadStep::Make }),
            (HelperError::Refused("no licence".into()), None, LoadCause::Refused { words: "no licence".into() }),
            (
                HelperError::Exited("it crashed".into()),
                Some(ExitStatus::from_raw(11)),
                LoadCause::Crashed { signal: Some(11), code: None },
            ),
            (
                HelperError::Broken("eof".into()),
                Some(ExitStatus::from_raw(3 << 8)),
                LoadCause::Crashed { signal: None, code: Some(3) },
            ),
            (HelperError::Broken("eof".into()), None, LoadCause::Broken { words: "the connection to it broke (eof)".into() }),
        ];
        for (why, status, cause) in rows {
            assert_eq!(cause_of(&why, status), cause, "{why:?} with {status:?}");
        }
    }

    #[derive(Default)]
    struct Threads(std::cell::Cell<usize>);

    impl Spawner for Threads {
        fn spawn(&self, _name: &'static str, _work: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }

        fn wake(&self) {}
    }

    #[test]
    fn a_plugin_whose_file_is_gone_is_not_found_and_starts_no_helper() {
        let dir = tempfile::tempdir().unwrap();
        let source = crate::PluginSource::Clap { library: dir.path().join("gone.clap"), id: "dev.paw.gone".into() };
        let factory = RemoteFactory { info: DeviceInfo::default(), argv: None, env: vec![], source: Some(source) };
        let threads = Threads::default();
        let mut starting = factory.start(48_000.0, 64, None, StartTest::default(), &threads).unwrap();
        let Some(Err(failure)) = starting.poll() else { panic!("the start did not fail at once") };
        assert_eq!(failure.cause, LoadCause::NotFound);
        assert_eq!(threads.0.get(), 0, "no helper and no wait for one");
    }

    #[test]
    fn what_a_helper_prints_goes_to_the_log_a_line_at_a_time() {
        let printed: &[u8] = b"using block size: 1024\r\nbuffersize changed to 128\n\xffend";
        let mut log = Vec::new();
        forward_output(printed, |line| log.push(line.to_string()));
        assert_eq!(log, ["using block size: 1024", "buffersize changed to 128", "\u{fffd}end"]);
    }

    #[test]
    fn a_line_with_no_end_goes_to_the_log_in_pieces_marked_as_cut() {
        let printed = vec![b'x'; 4096 + 10];
        let mut lines = Vec::new();
        forward_output(printed.as_slice(), |line| lines.push(line.to_string()));
        assert_eq!(lines.len(), 2, "two pieces");
        assert_eq!(lines[0], format!("{} [cut]", "x".repeat(4096)));
        assert_eq!(lines[1], "xxxxxxxxxx", "the rest, which the end of the output ends");
    }
}
