//! The thread of a MIDI client: the MIDI input (`midi`) and the MIDI
//! output (`midi_out`) each own one. It takes the commands of the main
//! thread, does the work of its client, and then sleeps with no timer until
//! a command, an event of the sequencer or the audio thread wakes it.
//!
//! The wake is an `eventfd` in the set of descriptors that the thread
//! waits on. A command writes it. The audio thread writes it only when the
//! thread sleeps ([`Wake::ring_if_asleep`]): at most one write for each
//! sleep, and none while the thread is awake.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, Ordering, fence};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::Result;
use rustix::event::{EventfdFlags, PollFd, PollFlags, eventfd, poll};

use crate::midi::PortInfo;

/// What the main thread asks of a client.
pub(crate) enum Command<S> {
    /// Make a port of our own by this name, or take it away.
    Open(String),
    Close(String),
    /// A setting of the client: the ports that the input listens to, the
    /// queue that the output reads.
    Set(S),
    /// End what is held, and stop the thread.
    Stop,
}

/// The work of one client of the sequencer, on its thread.
pub(crate) trait Client: Send + 'static {
    type Setting: Send + 'static;

    fn open_own(&mut self, name: String);
    fn close_own(&mut self, name: &str);
    fn set(&mut self, setting: Self::Setting);
    /// End what is held, before the thread stops.
    fn stop(&mut self);
    /// Do the work that is ready. `events` is true when the sequencer may
    /// have events to read.
    fn serve(&mut self, events: bool);
    /// The descriptors of the sequencer that the thread waits on.
    fn descriptors(&self) -> &[RawFd];
    /// Whether work came while the thread went to sleep: it then does not
    /// sleep.
    fn ready(&self) -> bool {
        false
    }
}

/// Wakes the thread of a client.
pub(crate) struct Wake {
    fd: OwnedFd,
    /// True while the thread sleeps or goes to sleep.
    asleep: AtomicBool,
}

impl Wake {
    pub(crate) fn new() -> io::Result<Self> {
        let fd = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
        Ok(Self { fd, asleep: AtomicBool::new(false) })
    }

    /// Wake the thread, also when it is awake: it then does its work once
    /// more. For the main thread.
    pub(crate) fn ring(&self) {
        rustix::io::write(&self.fd, &1u64.to_ne_bytes()).ok();
    }

    /// Wake the thread if it sleeps, after a push into a queue that it
    /// reads ([`Client::ready`] sees the push). For the audio thread: no
    /// lock, no allocation, no wait, and a system call only when the
    /// thread sleeps.
    pub(crate) fn ring_if_asleep(&self) {
        fence(Ordering::SeqCst);
        if self.asleep.swap(false, Ordering::SeqCst) {
            self.ring();
        }
    }

    /// Sleep until the wake rings or one of `fds` is readable, unless
    /// `ready` says that work came. The answer is whether one of `fds` is
    /// readable.
    fn sleep(&self, fds: &[RawFd], ready: impl Fn() -> bool) -> bool {
        self.asleep.store(true, Ordering::SeqCst);
        fence(Ordering::SeqCst);
        if ready() {
            self.asleep.store(false, Ordering::SeqCst);
            return false;
        }
        let mut set: Vec<PollFd> = fds
            .iter()
            .map(|fd| {
                // SAFETY: the client keeps its descriptors open while its thread runs, and `set` does not outlive this call.
                PollFd::from_borrowed_fd(unsafe { BorrowedFd::borrow_raw(*fd) }, PollFlags::IN)
            })
            .collect();
        set.push(PollFd::new(&self.fd, PollFlags::IN));
        while let Err(rustix::io::Errno::INTR) = poll(&mut set, None) {}
        self.asleep.store(false, Ordering::SeqCst);
        let events = set[..fds.len()].iter().any(|fd| !fd.revents().is_empty());
        let mut count = [0; 8];
        rustix::io::read(self.fd.as_fd(), &mut count).ok();
        events
    }
}

/// The running thread of a client. Dropping it stops the client.
pub(crate) struct ClientThread<S> {
    ports: Arc<Mutex<Vec<PortInfo>>>,
    commands: Sender<Command<S>>,
    wake: Arc<Wake>,
    thread: Option<JoinHandle<()>>,
}

impl<S: Send + 'static> ClientThread<S> {
    /// Start `client` on a thread called `name`. `ports` is the list that
    /// the client keeps of the ports, and `wake` wakes it.
    pub(crate) fn spawn<C: Client<Setting = S>>(
        name: &str,
        client: C,
        ports: Arc<Mutex<Vec<PortInfo>>>,
        wake: Arc<Wake>,
    ) -> Result<Self> {
        let (commands, rx) = channel();
        let woken = wake.clone();
        let thread = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || run(Worker { commands: rx, client }, &woken))?;
        Ok(Self { ports, commands, wake, thread: Some(thread) })
    }

    /// The ports, as the client last listed them.
    pub(crate) fn ports(&self) -> Vec<PortInfo> {
        self.ports.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Give the thread a command. The thread takes commands until it gets
    /// [`Command::Stop`], which only the drop sends.
    ///
    /// # Errors
    ///
    /// The thread stopped: it panicked.
    pub(crate) fn send(&self, command: Command<S>) -> Result<()> {
        anyhow::ensure!(self.commands.send(command).is_ok(), "the MIDI thread stopped");
        self.wake.ring();
        Ok(())
    }
}

impl<S> Drop for ClientThread<S> {
    fn drop(&mut self) {
        if self.commands.send(Command::Stop).is_ok() {
            self.wake.ring();
        }
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

/// What the thread owns. The fields drop in this order, also when the
/// client panics: the receiver goes first, so a send that fails after the
/// client is gone is certain to fail.
struct Worker<C: Client> {
    commands: Receiver<Command<C::Setting>>,
    client: C,
}

fn run<C: Client>(mut worker: Worker<C>, wake: &Wake) {
    let mut events = true;
    loop {
        for command in worker.commands.try_iter() {
            match command {
                Command::Open(name) => worker.client.open_own(name),
                Command::Close(name) => worker.client.close_own(&name),
                Command::Set(setting) => worker.client.set(setting),
                Command::Stop => return worker.client.stop(),
            }
        }
        worker.client.serve(events);
        events = wake.sleep(worker.client.descriptors(), || worker.client.ready());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the fake client did, in order.
    #[derive(Debug, PartialEq)]
    enum Did {
        Open(String),
        Set(u32),
        Serve,
        Sleep,
        Stop,
    }

    /// A client with no sequencer: it tells each step, and has work ready
    /// when `queued` holds some. A setting of 0 is a fault of the client:
    /// its thread panics.
    struct Fake {
        did: Sender<Did>,
        queued: Arc<AtomicBool>,
    }

    impl Client for Fake {
        type Setting = u32;

        fn open_own(&mut self, name: String) {
            self.did.send(Did::Open(name)).ok();
        }
        fn close_own(&mut self, _: &str) {}
        fn set(&mut self, setting: u32) {
            assert_ne!(setting, 0, "the fake client fails on a setting of 0");
            self.did.send(Did::Set(setting)).ok();
        }
        fn stop(&mut self) {
            self.did.send(Did::Stop).ok();
        }
        fn serve(&mut self, _: bool) {
            self.queued.store(false, Ordering::SeqCst);
            self.did.send(Did::Serve).ok();
        }
        fn descriptors(&self) -> &[RawFd] {
            &[]
        }
        fn ready(&self) -> bool {
            let ready = self.queued.load(Ordering::SeqCst);
            if !ready {
                self.did.send(Did::Sleep).ok();
            }
            ready
        }
    }

    #[test]
    fn the_thread_sleeps_until_a_command_or_the_audio_thread_wakes_it() {
        let (did, done) = channel();
        let queued = Arc::new(AtomicBool::new(false));
        let wake = Arc::new(Wake::new().expect("an eventfd"));
        let fake = Fake { did, queued: queued.clone() };
        let thread = ClientThread::spawn("test", fake, Arc::default(), wake.clone()).expect("a thread");
        let next = || done.recv().expect("the thread runs");
        assert_eq!([next(), next()], [Did::Serve, Did::Sleep], "it does its work once, then sleeps");

        thread.send(Command::Set(7)).expect("the thread runs");
        assert_eq!([next(), next(), next()], [Did::Set(7), Did::Serve, Did::Sleep], "a command wakes it");

        queued.store(true, Ordering::SeqCst);
        wake.ring_if_asleep();
        assert_eq!([next(), next()], [Did::Serve, Did::Sleep], "a push of the audio thread wakes it");

        thread.send(Command::Open("Loop".into())).expect("the thread runs");
        assert_eq!([next(), next(), next()], [Did::Open("Loop".into()), Did::Serve, Did::Sleep]);
        drop(thread);
        let rest: Vec<Did> = done.iter().collect();
        assert_eq!(rest, [Did::Stop], "the stop ends it, and it never woke with no cause");
    }

    #[test]
    fn a_command_to_a_thread_that_panicked_is_an_error() {
        let (did, done) = channel();
        let fake = Fake { did, queued: Arc::default() };
        let wake = Arc::new(Wake::new().expect("an eventfd"));
        let thread = ClientThread::spawn("test", fake, Arc::default(), wake).expect("a thread");
        thread.send(Command::Set(0)).expect("the thread runs until it takes the command");
        let _ = done.iter().count();
        let Err(error) = thread.send(Command::Set(1)) else { panic!("a command to a stopped thread went") };
        assert_eq!(error.to_string(), "the MIDI thread stopped");
    }
}
