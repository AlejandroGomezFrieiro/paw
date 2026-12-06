//! Helper processes and Unix sockets on a Unix system, with the feature
//! `native`.

#![expect(clippy::unwrap_used, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]

use std::collections::{BTreeMap, HashMap};
use std::fs::OpenOptions;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::task::AbortHandle;

use super::Wake;

/// How long a write may wait for the other side to make room.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SpawnOpts {
    pub env: BTreeMap<String, String>,
    pub cwd: Option<PathBuf>,
    /// File that receives the program's output and errors, appended to.
    /// Without it they are discarded. With `pipe` it receives the errors alone.
    pub log: Option<PathBuf>,
    /// Talk to the program over its standard input and output, as a
    /// language server is talked to.
    pub pipe: bool,
    /// The program runs until something stops it (a tracker, a server): its
    /// running is not work that paw waits for. Paw waits for it until it
    /// writes to its `log` for the first time, and after it was asked to
    /// stop, until it ends. Ignored with `pipe`.
    pub until_stopped: bool,
}

/// What a piped process has written that has not been read yet.
#[derive(Default)]
struct Output {
    bytes: Vec<u8>,
    /// The process closed its output (it ended, most likely).
    closed: bool,
    /// `arrived` has named it already; reading it lets it be named again,
    /// unless the read gave the end.
    told: bool,
    /// The kernel wrote to the process, and it has written nothing since:
    /// it has an answer to give.
    asked: bool,
}

impl Output {
    /// Bytes or the end came, and `arrived` has not named them yet: the
    /// next turn of the loop has news to give, so the helper still counts
    /// as at work. Else a wait could see the end of the output before the
    /// turn that makes its event, and let schedule time pass.
    fn unnamed(&self) -> bool {
        !self.told && (self.closed || !self.bytes.is_empty())
    }
}

/// The kernel's ends of a piped process's input and output.
struct Pipe {
    input: Option<ChildStdin>,
    output: Arc<Mutex<Output>>,
    /// The task reading `output`, stopped when the process is forgotten,
    /// even if something the process started still holds its output open.
    reading: AbortHandle,
    /// The kernel has written to the process (see [`Io::awaited`]).
    written: bool,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        self.reading.abort();
    }
}

/// A process that runs until it is stopped (`SpawnOpts::until_stopped`).
struct Lasting {
    log: Option<PathBuf>,
    /// The size of the log at the start: the process has spoken when it is bigger.
    log_start: u64,
    /// The process was asked to finish, and ends soon.
    stopping: bool,
}

impl Lasting {
    /// Paw waits for the process while it starts (it has written nothing) or ends.
    fn owes(&self) -> bool {
        let silent = self.log.as_ref().is_some_and(|path| {
            std::fs::metadata(path).map_or(true, |meta| meta.len() <= self.log_start)
        });
        self.stopping || silent
    }
}

#[derive(Default)]
pub(crate) struct Io {
    next: u64,
    procs: HashMap<u64, Child>,
    lasting: HashMap<u64, Lasting>,
    pipes: HashMap<u64, Pipe>,
    listeners: HashMap<u64, (UnixListener, PathBuf)>,
    streams: HashMap<u64, UnixStream>,
    wake: Option<Wake>,
}

impl Io {
    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Have `wake` called whenever a piped process writes or ends.
    pub(crate) fn on_output(&mut self, wake: Wake) {
        self.wake = Some(wake);
    }

    pub(crate) fn spawn(&mut self, argv: &[String], opts: SpawnOpts) -> Result<u64> {
        let (program, args) = argv.split_first().context("nothing to run")?;
        let mut command = Command::new(program);
        // A group of its own, so that `kill` ends what the helper started too.
        command.args(args).envs(&opts.env).process_group(0);
        if let Some(cwd) = &opts.cwd {
            command.current_dir(cwd);
        }
        let log = match &opts.log {
            Some(path) => Some({
                // The folder of the log can be new: a fresh state folder
                // has no subfolders yet.
                if let Some(folder) = path.parent() {
                    std::fs::create_dir_all(folder).with_context(|| format!("making {}", folder.display()))?;
                }
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .with_context(|| format!("opening {}", path.display()))?
            }),
            None => None,
        };
        if opts.pipe {
            command.stdin(Stdio::piped()).stdout(Stdio::piped());
        } else {
            command.stdin(Stdio::null());
            match &log {
                Some(file) => command.stdout(file.try_clone()?),
                None => command.stdout(Stdio::null()),
            };
        }
        match log {
            Some(file) => command.stderr(file),
            None => command.stderr(Stdio::null()),
        };
        // A helper has no reason to outlive the program that drives it: if
        // the program ends without stopping it, however it ends, the helper
        // is asked to finish.
        #[cfg(target_os = "linux")]
        // SAFETY: the closure runs between fork and exec and calls only `prctl` (through
        // rustix, a bare syscall), which is async-signal-safe; it takes no lock and does not
        // allocate.
        unsafe {
            command.pre_exec(|| {
                let _ = rustix::process::set_parent_process_death_signal(Some(
                    rustix::process::Signal::TERM,
                ));
                Ok(())
            });
        }
        let mut child = command
            .spawn()
            .with_context(|| format!("starting {program}"))?;
        let id = self.id();
        if opts.pipe {
            let input = child.stdin.take().context("no pipe to the program")?;
            let from = child.stdout.take().context("no pipe from the program")?;
            // A write waits with a limit of its own rather than hold the
            // kernel up for as long as the program does not read.
            if let Ok(flags) = rustix::fs::fcntl_getfl(&input) {
                let _ = rustix::fs::fcntl_setfl(&input, flags | rustix::fs::OFlags::NONBLOCK);
            }
            let output = Arc::new(Mutex::new(Output::default()));
            let reading = crate::io_runtime::handle().and_then(|runtime| {
                let _inside = runtime.enter();
                let from = tokio::process::ChildStdout::from_std(from)?;
                let read = reader(from, output.clone(), self.wake.clone());
                Ok(runtime.spawn(read).abort_handle())
            });
            let reading = match reading {
                Ok(reading) => reading,
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(err).context("starting to read the program's output");
                }
            };
            self.pipes.insert(id, Pipe { input: Some(input), output, reading, written: false });
        }
        if opts.until_stopped && !opts.pipe {
            let log_start = opts
                .log
                .as_ref()
                .and_then(|path| std::fs::metadata(path).ok())
                .map_or(0, |meta| meta.len());
            self.lasting.insert(id, Lasting { log: opts.log.clone(), log_start, stopping: false });
        }
        self.procs.insert(id, child);
        Ok(id)
    }

    /// The piped processes that have written something, or ended, since they
    /// were last read. Each is named once until it is read again.
    pub(crate) fn arrived(&mut self) -> Vec<u64> {
        let mut ids = Vec::new();
        for (id, pipe) in &self.pipes {
            let mut output = pipe.output.lock().unwrap();
            if output.unnamed() {
                output.told = true;
                ids.push(*id);
            }
        }
        ids.sort_unstable();
        ids
    }

    /// The helpers that paw waits for (`paw.api.pending`): a piped process
    /// that has not answered what the kernel wrote to it, one that the kernel
    /// never wrote to or whose input it closed (it works on its own until it
    /// ends), one whose output or end the loop has not named yet, and the
    /// other processes that still run. A piped process that answered and
    /// waits for more input is not waited for.
    pub(crate) fn awaited(&mut self) -> usize {
        let pipes = self
            .pipes
            .values()
            .filter(|pipe| {
                let output = pipe.output.lock().unwrap();
                output.unnamed() || (!output.closed && (output.asked || !pipe.written || pipe.input.is_none()))
            })
            .count();
        pipes + self.running_unpiped()
    }

    /// The processes started without pipes that still run. A process that
    /// runs until it is stopped counts only while it starts or ends.
    fn running_unpiped(&mut self) -> usize {
        let mut running = 0;
        for (id, child) in &mut self.procs {
            if self.pipes.contains_key(id) || !matches!(child.try_wait(), Ok(None)) {
                continue;
            }
            if self.lasting.get(id).is_none_or(Lasting::owes) {
                running += 1;
            }
        }
        running
    }

    /// Work in flight in other processes (`paw.api.pending`): the piped
    /// processes that have not closed their output or whose end the loop
    /// has not named yet, and the other processes that still run (a
    /// download that writes to a file).
    pub(crate) fn working(&mut self) -> usize {
        let open_pipes = self
            .pipes
            .values()
            .filter(|pipe| {
                let output = pipe.output.lock().unwrap();
                !output.closed || output.unnamed()
            })
            .count();
        open_pipes + self.running_unpiped()
    }

    /// Up to `max` bytes a piped process has written: empty when nothing is
    /// waiting, `None` once it has closed its output and all of it was read.
    pub(crate) fn read_output(&mut self, id: u64, max: usize) -> Result<Option<Vec<u8>>> {
        let pipe = self
            .pipes
            .get(&id)
            .with_context(|| format!("no process {id} with pipes"))?;
        let mut output = pipe.output.lock().unwrap();
        // A read of the end leaves nothing to name again; any other read
        // lets the next bytes be named.
        output.told = output.closed && output.bytes.is_empty();
        if output.bytes.is_empty() {
            return Ok((!output.closed).then(Vec::new));
        }
        let n = max.clamp(1, 1 << 24).min(output.bytes.len());
        Ok(Some(output.bytes.drain(..n).collect()))
    }

    /// Write all of `data` to a piped process's input, waiting for room if
    /// it is slow to read.
    pub(crate) fn write_input(&mut self, id: u64, data: &[u8]) -> Result<()> {
        let pipe = self
            .pipes
            .get_mut(&id)
            .with_context(|| format!("no process {id} with pipes"))?;
        let input = pipe
            .input
            .as_mut()
            .with_context(|| format!("the input of process {id} is closed"))?;
        // Asked before the bytes go: an answer can come before the write returns.
        pipe.written = true;
        pipe.output.lock().unwrap().asked = true;
        write_all(input, data, || format!("process {id}"))
    }

    /// Close a piped process's input, which tells most programs to finish.
    pub(crate) fn close_input(&mut self, id: u64) -> Result<()> {
        self.pipes
            .get_mut(&id)
            .with_context(|| format!("no process {id} with pipes"))?
            .input = None;
        Ok(())
    }

    /// `{ running, code, pid }`; `code` is nil while running or when a signal ended it.
    pub(crate) fn status(&mut self, id: u64) -> Result<Value> {
        let child = self
            .procs
            .get_mut(&id)
            .with_context(|| format!("no process {id}"))?;
        let pid = child.id();
        Ok(match child.try_wait()? {
            None => json!({ "running": true, "pid": pid }),
            Some(status) => json!({ "running": false, "code": status.code(), "pid": pid }),
        })
    }

    /// Ask a process to finish, as Ctrl-C in a terminal would, and leave it
    /// the time to: `status` says when it has, and `kill` forgets it.
    pub(crate) fn stop(&mut self, id: u64) -> Result<()> {
        let child = self
            .procs
            .get_mut(&id)
            .with_context(|| format!("no process {id}"))?;
        if let Some(lasting) = self.lasting.get_mut(&id) {
            lasting.stopping = true;
        }
        if child.try_wait()?.is_none() {
            // The child has not been reaped (`try_wait` found it running), so its pid is
            // still ours.
            if let Some(pid) = rustix::process::Pid::from_raw(child.id() as i32) {
                let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
            }
        }
        Ok(())
    }

    /// Stop a process and forget it.
    pub(crate) fn kill(&mut self, id: u64) {
        self.pipes.remove(&id);
        self.lasting.remove(&id);
        if let Some(mut child) = self.procs.remove(&id) {
            if let Some(group) = rustix::process::Pid::from_raw(child.id() as i32) {
                let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Listen on a socket file, replacing a stale one.
    pub(crate) fn listen(&mut self, path: PathBuf) -> Result<u64> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path)
            .with_context(|| format!("listening on {}", path.display()))?;
        listener.set_nonblocking(true)?;
        let id = self.id();
        self.listeners.insert(id, (listener, path));
        Ok(id)
    }

    pub(crate) fn connect(&mut self, path: PathBuf) -> Result<u64> {
        let stream = UnixStream::connect(&path)
            .with_context(|| format!("connecting to {}", path.display()))?;
        stream.set_nonblocking(true)?;
        let id = self.id();
        self.streams.insert(id, stream);
        Ok(id)
    }

    /// A connection waiting on a listener, if there is one.
    pub(crate) fn accept(&mut self, id: u64) -> Result<Option<u64>> {
        let (listener, _) = self
            .listeners
            .get(&id)
            .with_context(|| format!("no listener {id}"))?;
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(true)?;
                let id = self.id();
                self.streams.insert(id, stream);
                Ok(Some(id))
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Up to `max` bytes that have arrived: empty when nothing has, `None`
    /// once the other side has closed the connection.
    pub(crate) fn read(&mut self, id: u64, max: usize) -> Result<Option<Vec<u8>>> {
        let stream = self
            .streams
            .get_mut(&id)
            .with_context(|| format!("no connection {id}"))?;
        let mut buf = vec![0u8; max.clamp(1, 1 << 24)];
        loop {
            return match stream.read(&mut buf) {
                Ok(0) => Ok(None),
                Ok(n) => {
                    buf.truncate(n);
                    Ok(Some(buf))
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => Ok(Some(Vec::new())),
                Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                Err(err) if err.kind() == ErrorKind::ConnectionReset => Ok(None),
                Err(err) => Err(err.into()),
            };
        }
    }

    /// Write all of `data`, waiting for room if the other side is slow.
    pub(crate) fn write(&mut self, id: u64, data: &[u8]) -> Result<()> {
        let stream = self
            .streams
            .get_mut(&id)
            .with_context(|| format!("no connection {id}"))?;
        write_all(stream, data, || format!("connection {id}"))
    }

    /// Close a connection or a listener, removing a listener's socket file.
    pub(crate) fn close(&mut self, id: u64) {
        self.streams.remove(&id);
        if let Some((_, path)) = self.listeners.remove(&id) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Write all of `data` to something that does not block, waiting for room
/// for at most `WRITE_TIMEOUT`.
#[expect(clippy::disallowed_methods, reason = "a budget of wall time for a write to a peer that does not read")]
fn write_all(to: &mut (impl Write + AsFd), data: &[u8], name: impl Fn() -> String) -> Result<()> {
    let deadline = Instant::now() + WRITE_TIMEOUT;
    let mut rest = data;
    while !rest.is_empty() {
        match to.write(rest) {
            Ok(0) => bail!("{} is closed", name()),
            Ok(n) => rest = &rest[n..],
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    bail!("{} stopped taking data", name());
                }
                wait_for_room(&*to, left)?;
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(err) if err.kind() == ErrorKind::BrokenPipe => bail!("{} is closed", name()),
            Err(err) => return Err(err.into()),
        }
    }
    Ok(())
}

/// Wait until `fd` takes data, is closed or fails, or `within` has passed;
/// the write that follows tells which.
fn wait_for_room(fd: impl AsFd, within: Duration) -> Result<()> {
    // `within` is at most WRITE_TIMEOUT, which a Timespec holds.
    let within = Timespec::try_from(within).context("a time limit too long to wait")?;
    let mut fds = [PollFd::new(&fd, PollFlags::OUT)];
    match poll(&mut fds, Some(&within)) {
        Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
        Err(err) => Err(std::io::Error::from(err).into()),
    }
}

/// What the task reading a piped process's output does: keep what arrives
/// until it is read, and wake the kernel.
async fn reader(mut from: impl AsyncRead + Unpin, to: Arc<Mutex<Output>>, wake: Option<Wake>) {
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = match from.read(&mut buf).await {
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Ok(n) => n,
            Err(_) => 0,
        };
        {
            let mut output = to.lock().unwrap();
            if n == 0 {
                output.closed = true;
            } else {
                output.bytes.extend_from_slice(&buf[..n]);
                output.asked = false;
            }
        }
        if let Some(wake) = &wake {
            wake();
        }
        if n == 0 {
            return;
        }
    }
}

impl Drop for Io {
    fn drop(&mut self) {
        let ids: Vec<u64> = self.listeners.keys().copied().collect();
        for id in ids {
            self.close(id);
        }
        self.streams.clear();
        for pipe in self.pipes.values_mut() {
            pipe.input = None;
        }
        // A closed connection is how most helpers learn to quit, so give them a
        // moment to finish what they are writing before stopping them.
        wait_for_exits(self.procs.values_mut(), HELPERS_FINISH);
        let ids: Vec<u64> = self.procs.keys().copied().collect();
        for id in ids {
            self.kill(id);
        }
    }
}

/// How long the helpers have to finish when the kernel ends.
const HELPERS_FINISH: Duration = Duration::from_millis(500);

/// Wait until each child that runs has ended, at most `limit` of wall
/// time. The wait is on the end of each process (a pidfd that can be read
/// when the process ends), not in a loop of sleeps.
#[cfg(target_os = "linux")]
#[expect(clippy::disallowed_methods, reason = "a budget of wall time for the helpers to finish at the end")]
fn wait_for_exits<'a>(children: impl Iterator<Item = &'a mut Child>, limit: Duration) {
    use rustix::process::{Pid, PidfdFlags, pidfd_open};
    let mut running: Vec<_> = children
        .filter_map(|child| matches!(child.try_wait(), Ok(None)).then(|| child.id()))
        .filter_map(|pid| Pid::from_raw(pid as i32))
        .filter_map(|pid| pidfd_open(pid, PidfdFlags::empty()).ok())
        .collect();
    let deadline = Instant::now() + limit;
    while !running.is_empty() {
        let left = deadline.saturating_duration_since(Instant::now());
        let Ok(left) = Timespec::try_from(left) else { return };
        if left.tv_sec == 0 && left.tv_nsec == 0 {
            return;
        }
        let mut fds: Vec<PollFd<'_>> = running.iter().map(|fd| PollFd::new(fd, PollFlags::IN)).collect();
        match poll(&mut fds, Some(&left)) {
            Ok(0) => return,
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(_) => return,
        }
        let ended: Vec<bool> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();
        drop(fds);
        let mut ended = ended.into_iter();
        running.retain(|_| !ended.next().unwrap_or(false));
    }
}

/// Wait until each child that runs has ended, at most `limit` of wall
/// time. A system with no pidfd looks at the children again and again.
#[cfg(not(target_os = "linux"))]
#[expect(clippy::disallowed_methods, reason = "a budget of wall time for the helpers to finish at the end")]
fn wait_for_exits<'a>(children: impl Iterator<Item = &'a mut Child>, limit: Duration) {
    let mut children: Vec<&mut Child> = children.collect();
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline && children.iter_mut().any(|child| matches!(child.try_wait(), Ok(None))) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Receiver;

    /// An `Io` that counts how often it was woken, and a channel that
    /// gets one message for each wake.
    fn counted() -> (Io, Arc<AtomicUsize>, Receiver<()>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let (rang, ring) = std::sync::mpsc::channel();
        let mut io = Io::default();
        let count = wakes.clone();
        io.on_output(Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            let _ = rang.send(());
        }));
        (io, wakes, ring)
    }

    fn piped(io: &mut Io, script: &str) -> u64 {
        let argv = ["sh", "-c", script].map(String::from);
        io.spawn(&argv, SpawnOpts { pipe: true, ..Default::default() }).unwrap()
    }

    /// Everything a process writes until it closes its output, read as the
    /// kernel would: when it is named as having written. Each wait is a
    /// wait for a wake of the process.
    fn read_to_end(io: &mut Io, ring: &Receiver<()>, id: u64) -> Vec<u8> {
        let mut all = Vec::new();
        loop {
            until_arrived(io, ring, id);
            loop {
                match io.read_output(id, 7).unwrap() {
                    None => return all,
                    Some(bytes) if bytes.is_empty() => break,
                    Some(bytes) => all.extend(bytes),
                }
            }
        }
    }

    /// Wait until the process is named as having written: a wake for each
    /// check that finds it not named (the stall guard of the test is the
    /// only limit).
    fn until_arrived(io: &mut Io, ring: &Receiver<()>, id: u64) {
        while !io.arrived().contains(&id) {
            ring.recv().expect("a wake of the process");
        }
    }

    #[test]
    fn a_piped_process_answers_what_it_is_sent_and_wakes_the_kernel() {
        let (mut io, wakes, ring) = counted();
        let id = piped(&mut io, "cat");
        let line = b"{\"jsonrpc\":\"2.0\",\"method\":\"ping\"}\n";
        io.write_input(id, line).unwrap();
        io.close_input(id).unwrap();
        assert_eq!(read_to_end(&mut io, &ring, id), line.to_vec());
        assert!(wakes.load(Ordering::SeqCst) >= 2, "woken for the bytes and for the end");
        assert!(io.write_input(id, b"more").is_err(), "nothing goes into a closed input");
        io.kill(id);
        assert!(io.read_output(id, 1).is_err(), "a killed process is forgotten");
    }

    #[test]
    fn a_write_larger_than_the_pipe_waits_for_the_reader_to_make_room() {
        let (mut io, _, ring) = counted();
        let id = piped(&mut io, "wc -c");
        io.write_input(id, &vec![b'x'; 1 << 20]).unwrap();
        io.close_input(id).unwrap();
        let count = String::from_utf8(read_to_end(&mut io, &ring, id)).unwrap();
        assert_eq!(count.trim(), "1048576");
    }

    #[test]
    fn a_server_is_awaited_until_it_answers_and_after_its_input_is_closed() {
        let (mut io, _, ring) = counted();
        let id = piped(&mut io, "cat");
        assert_eq!(io.awaited(), 1, "a process never written to works on its own");
        io.write_input(id, b"ping\n").unwrap();
        until_arrived(&mut io, &ring, id);
        assert_eq!(io.awaited(), 0, "it answered and waits for more");
        io.read_output(id, 100).unwrap();
        io.write_input(id, b"again\n").unwrap();
        assert_eq!(io.awaited(), 1, "it owes an answer");
        io.close_input(id).unwrap();
        read_to_end(&mut io, &ring, id);
        assert_eq!(io.awaited(), 0, "it ended");
        io.kill(id);
    }

    fn unpiped(io: &mut Io, until_stopped: bool, log: Option<PathBuf>) -> u64 {
        let argv = ["sleep", "60"].map(String::from);
        io.spawn(&argv, SpawnOpts { until_stopped, log, ..Default::default() }).unwrap()
    }

    #[test]
    fn a_kill_ends_the_processes_that_the_helper_started() {
        use rustix::process::{Pid, PidfdFlags, pidfd_open};
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("never");
        rustix::fs::mknodat(rustix::fs::CWD, &fifo, rustix::fs::FileType::Fifo, rustix::fs::Mode::from_raw_mode(0o600), 0).unwrap();
        let (mut io, _, ring) = counted();
        let id = piped(&mut io, &format!("read x < '{}' & echo $!; wait", fifo.display()));
        until_arrived(&mut io, &ring, id);
        let line = io.read_output(id, 100).unwrap().unwrap();
        let pid: i32 = String::from_utf8(line).unwrap().trim().parse().unwrap();
        let grandchild = pidfd_open(Pid::from_raw(pid).unwrap(), PidfdFlags::empty()).unwrap();
        io.kill(id);
        let mut waiting = [PollFd::new(&grandchild, PollFlags::IN)];
        poll(&mut waiting, None).unwrap();
        assert!(waiting[0].revents().contains(PollFlags::IN), "the process that waits on the FIFO ended with its helper");
    }

    #[test]
    fn a_process_that_runs_until_it_is_stopped_is_not_awaited() {
        let mut io = Io::default();
        let lasting = unpiped(&mut io, true, None);
        assert_eq!((io.awaited(), io.working()), (0, 0), "nothing waits for it");
        io.kill(lasting);
    }

    #[test]
    fn a_process_that_runs_until_it_is_stopped_is_awaited_until_it_writes_to_its_log() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("run.log");
        let mut io = Io::default();
        let id = unpiped(&mut io, true, Some(log.clone()));
        assert_eq!((io.awaited(), io.working()), (1, 1), "it starts and has said nothing");
        std::fs::write(&log, "listening\n").unwrap();
        assert_eq!((io.awaited(), io.working()), (0, 0), "it has said something and runs on");
        io.kill(id);
    }

    #[test]
    fn a_process_that_was_asked_to_stop_is_owed_until_it_ends() {
        let mut lasting = Lasting { log: None, log_start: 0, stopping: false };
        assert!(!lasting.owes(), "it runs on");
        lasting.stopping = true;
        assert!(lasting.owes(), "it was asked to finish and has not");
        let mut io = Io::default();
        let id = unpiped(&mut io, true, None);
        io.stop(id).unwrap();
        assert!(io.lasting[&id].stopping, "stop marks the process");
        io.kill(id);
    }

    #[test]
    fn an_unpiped_process_that_is_not_marked_is_awaited_while_it_runs() {
        let mut io = Io::default();
        let work = unpiped(&mut io, false, None);
        assert_eq!((io.awaited(), io.working()), (1, 1), "a download is work");
        io.kill(work);
        assert_eq!((io.awaited(), io.working()), (0, 0), "forgotten");
    }

    #[test]
    fn a_helper_that_ended_is_awaited_until_the_loop_names_its_end() {
        let mut io = Io::default();
        let (rang, ring) = std::sync::mpsc::channel();
        io.on_output(Arc::new(move || {
            let _ = rang.send(());
        }));
        let id = piped(&mut io, "exit 0");
        io.close_input(id).unwrap();
        // The process writes nothing: its one wake is the end of its output.
        ring.recv().expect("a wake for the end of the output");
        assert_eq!((io.awaited(), io.working()), (1, 1), "its end is news for the next turn");
        assert_eq!(io.arrived(), vec![id]);
        assert_eq!((io.awaited(), io.working()), (0, 0), "named: the event has it");
        io.kill(id);
    }

    #[test]
    fn a_process_is_named_once_until_it_is_read() {
        let (mut io, _, ring) = counted();
        let id = piped(&mut io, "printf one; read _; printf two");
        until_arrived(&mut io, &ring, id);
        assert!(io.arrived().is_empty(), "not named again before it is read");
        assert_eq!(io.read_output(id, 100).unwrap(), Some(b"one".to_vec()));
        assert_eq!(io.read_output(id, 100).unwrap(), Some(Vec::new()), "nothing more yet");
        io.write_input(id, b"\n").unwrap();
        assert_eq!(read_to_end(&mut io, &ring, id), b"two".to_vec());
    }

    #[test]
    fn the_end_of_the_kernel_waits_for_the_helpers_to_end_and_not_for_its_limit() {
        let mut io = Io::default();
        let dir = tempfile::tempdir().unwrap();
        let done = dir.path().join("done");
        let script = format!("cat >/dev/null; echo done > '{}'", done.display());
        let id = piped(&mut io, &script);
        io.pipes.get_mut(&id).unwrap().input = None;
        wait_for_exits(io.procs.values_mut(), Duration::from_secs(3600));
        assert_eq!(std::fs::read_to_string(&done).unwrap(), "done\n", "the helper finished its work");
        assert!(io.procs.values_mut().all(|child| matches!(child.try_wait(), Ok(Some(_)))));
    }

    #[test]
    fn a_piped_process_writes_its_errors_to_the_log_and_not_the_pipe() {
        let (mut io, _, ring) = counted();
        let dir = tempfile::tempdir().unwrap();
        // The folder of the log does not exist yet.
        let log = dir.path().join("logs").join("helper.log");
        let argv = ["sh", "-c", "echo out; echo err >&2"].map(String::from);
        let opts = SpawnOpts { pipe: true, log: Some(log.clone()), ..Default::default() };
        let id = io.spawn(&argv, opts).unwrap();
        assert_eq!(read_to_end(&mut io, &ring, id), b"out\n".to_vec());
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "err\n");
    }
}
