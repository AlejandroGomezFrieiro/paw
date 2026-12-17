//! MIDI output to hardware and other programs, through the ALSA sequencer.
//!
//! A part can send what it plays to a port. The audio thread stamps each
//! message with when it is to be heard, on the clock of [`clock_ns`], and
//! pushes it into a lock-free queue. A thread of its own reads the queue and
//! hands each message to the sequencer, scheduled on a sequencer queue at
//! that time in real time: it leaves on time however late the thread itself
//! wakes. The thread sleeps with no timer, and the audio thread wakes it
//! after a callback that pushed messages, with one system call only when it
//! sleeps (see `midi_thread`). The audio is heard later than
//! it is made (the output's latency, and the delay that lines plugins up),
//! so the messages are stamped that much later too, and an instrument on
//! the port sounds together with the parts.
//!
//! What leaves is MIDI 2.0 where the port takes Universal MIDI Packets (the
//! sequencer and the port's program both speak MIDI 2.0), and otherwise the
//! MIDI 1.0 form the part's route asks for, plain, MPE or with fourteen-bit
//! controllers ([`crate::midi_form`]).
//!
//! The thread remembers the notes it has sent on, and when a part stops or
//! jumps (an `AllNotesOff` from the engine) it ends them with note-offs and
//! an All Notes Off on each channel that had one.
//!
//! It can also make ports of its own that other programs read from
//! ([`MidiOutputs::open_port`]): what a part sends there goes to whoever
//! is subscribed, a synth in another program for one.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use anyhow::Result;
use paw_types::{EventKind, midi_form::{Form, Wire}};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::midi::PortInfo;
use crate::midi_thread::{ClientThread, Command, Wake};

/// The name of the sequencer client that sends: its ports are not read
/// back as MIDI input.
pub const CLIENT: &str = "paw out";

/// Messages that may wait between the audio thread and the sender.
pub const MIDI_OUT_CAPACITY: usize = 4096;

/// A message for a port: when it is to be heard, on [`clock_ns`]; the
/// port's [`port_key`](crate::midi::port_key); and what goes there.
#[derive(Clone, Copy, Debug)]
pub struct MidiOut {
    pub at: u64,
    pub port: u32,
    pub message: Message,
}

/// What goes to a port.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    /// What a part plays, on the channel it goes out on, in the form that
    /// the part's route sends in.
    Event { form: Form, kind: EventKind },
    /// A message of the song's clock, for gear that plays in time.
    Clock(ClockMessage),
}

/// The MIDI 1.0 system messages that keep other gear in time with the
/// song. They have no channel and no form: each port gets the same bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockMessage {
    /// 24 for each quarter note while the song plays (0xF8).
    Tick,
    /// Play from the start of the song (0xFA).
    Start,
    /// Play from the last song position (0xFB).
    Continue,
    /// Stop (0xFC).
    Stop,
    /// Where the song continues, in sixteenth notes from its start (0xF2):
    /// 14 bits, up to 16383.
    SongPosition(u16),
}

impl ClockMessage {
    /// The bytes of the message as they leave.
    pub fn wire(self) -> Wire {
        match self {
            Self::Tick => Wire::Midi1([0xF8, 0, 0], 1),
            Self::Start => Wire::Midi1([0xFA, 0, 0], 1),
            Self::Continue => Wire::Midi1([0xFB, 0, 0], 1),
            Self::Stop => Wire::Midi1([0xFC, 0, 0], 1),
            Self::SongPosition(at) => {
                Wire::Midi1([0xF2, (at & 0x7F) as u8, ((at >> 7) & 0x7F) as u8], 3)
            }
        }
    }
}

/// The most ports that get the song's clock.
pub const MAX_CLOCK_PORTS: usize = 8;

/// The ports that get the song's clock, by their
/// [`port_key`](crate::midi::port_key): a fixed list, so that the audio
/// thread takes it with no allocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockPorts {
    keys: [u32; MAX_CLOCK_PORTS],
    len: usize,
}

impl ClockPorts {
    /// The ports with these keys, or `None` for more than
    /// [`MAX_CLOCK_PORTS`].
    pub fn new(keys: &[u32]) -> Option<Self> {
        let mut ports = Self::default();
        ports.keys.get_mut(..keys.len())?.copy_from_slice(keys);
        ports.len = keys.len();
        Some(ports)
    }

    pub fn keys(&self) -> &[u32] {
        &self.keys[..self.len]
    }
}

/// Nanoseconds on a clock shared by the audio thread and the sender: a
/// monotonic one, from the first time it is asked.
pub fn clock_ns() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    u64::try_from(EPOCH.get_or_init(Instant::now).elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// The end of a queue of MIDI out that an engine pushes into
/// ([`EngineHandle::set_midi_output`](crate::EngineHandle::set_midi_output)),
/// with the wake of the thread that reads the other end.
pub struct MidiOutQueue {
    tx: Producer<MidiOut>,
    wake: Option<Arc<Wake>>,
}

impl MidiOutQueue {
    /// A queue that no thread waits on, and its other end, for a reader
    /// that polls (a test, a render).
    #[must_use]
    pub fn unwatched() -> (Self, Consumer<MidiOut>) {
        let (tx, rx) = RingBuffer::new(MIDI_OUT_CAPACITY);
        (Self { tx, wake: None }, rx)
    }

    /// Where the messages go in.
    pub fn producer(&mut self) -> &mut Producer<MidiOut> {
        &mut self.tx
    }

    /// True when messages wait in the queue.
    #[must_use]
    pub fn has_messages(&self) -> bool {
        self.tx.slots() < self.tx.buffer().capacity()
    }

    /// Wake the thread that reads the queue, if it sleeps: the audio
    /// thread calls it after a callback that left messages in the queue.
    /// The thread sleeps with no timer between the messages, and so costs
    /// nothing at rest.
    pub fn wake_reader(&self) {
        if let Some(wake) = &self.wake {
            wake.ring_if_asleep();
        }
    }
}

/// The running MIDI output thread. Dropping it ends every note it started.
pub struct MidiOutputs {
    thread: ClientThread<Consumer<MidiOut>>,
    wake: Arc<Wake>,
}

impl MidiOutputs {
    /// Whether this build writes to MIDI ports. A build without them (in a
    /// BrowserPod pod, for example) has no ports to tell the user about.
    pub const SUPPORTED: bool = cfg!(feature = "midi");

    pub fn start() -> Result<Self> {
        let ports = Arc::new(Mutex::new(Vec::new()));
        let client = imp::Client::open(ports.clone())?;
        let wake = Arc::new(Wake::new()?);
        Ok(Self { thread: ClientThread::spawn("paw-midi-out", client, ports, wake.clone())?, wake })
    }

    /// Every port that can be sent MIDI, and ours that others read from
    /// (`own`).
    pub fn ports(&self) -> Vec<PortInfo> {
        self.thread.ports()
    }

    /// A new queue whose messages this thread sends, in place of the
    /// queue before: give it to an engine
    /// ([`EngineHandle::set_midi_output`](crate::EngineHandle::set_midi_output)).
    ///
    /// # Errors
    ///
    /// The thread of the output stopped.
    pub fn queue(&self) -> Result<MidiOutQueue> {
        let (tx, rx) = RingBuffer::new(MIDI_OUT_CAPACITY);
        self.thread.send(Command::Set(rx))?;
        Ok(MidiOutQueue { tx, wake: Some(self.wake.clone()) })
    }

    /// Make a port of this program's that other programs read MIDI from,
    /// shown to them as `paw out: <name>`; parts send to it by `name`.
    ///
    /// # Errors
    ///
    /// The thread of the output stopped.
    pub fn open_port(&self, name: &str) -> Result<()> {
        self.thread.send(Command::Open(name.to_string()))
    }

    /// Take away a port made by `open_port`, ending the notes sent there.
    ///
    /// # Errors
    ///
    /// The thread of the output stopped.
    pub fn close_port(&self, name: &str) -> Result<()> {
        self.thread.send(Command::Close(name.to_string()))
    }
}

#[cfg(feature = "midi")]
mod route;

#[cfg(feature = "midi")]
mod imp {
    #![expect(clippy::cast_lossless, reason = "debt: pay down")]
    #![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
    #![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]
    #![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
    use std::ffi::c_int;
    use std::os::fd::RawFd;

    use alsa_sys::*;

    use super::route::{Dest, Output, Route, Router, queue_time};
    use super::*;
    use crate::alsa::{Caps, EVENT_UMP, OPEN_DUPLEX, Seq, check};
    use crate::midi::port_key;

    /// Sent at once rather than through a queue.
    const QUEUE_DIRECT: u8 = 253;
    /// The destination that stands for every subscriber of the source.
    const SUBSCRIBERS: u8 = 254;
    const UNKNOWN: u8 = 253;
    /// A time stamp in real time, from the queue's start.
    const TIME_STAMP_REAL: u8 = 1;
    /// The catch-all input of this program's MIDI input, which would send
    /// what it is sent straight back to the parts that send it.
    const OWN_INPUT: &str = "paw: input";

    /// The sequencer client of the output, on its thread.
    pub(super) struct Client {
        sink: Sink,
        fds: Vec<RawFd>,
        /// Whether the client speaks MIDI 2.0, and so reads packets.
        ump: bool,
        me: i32,
        router: Router,
        rx: Option<Consumer<MidiOut>>,
        ports: Arc<Mutex<Vec<PortInfo>>>,
    }

    impl Client {
        /// Open the client, with its port that sends to other programs'
        /// ports, a private port that hears the ports that come and go,
        /// and the sequencer queue that the messages wait in.
        pub(super) fn open(ports: Arc<Mutex<Vec<PortInfo>>>) -> Result<Self> {
            let (seq, ump) = Seq::open(c"paw out", OPEN_DUPLEX, false)?;
            let port = seq.create_port("output", Caps::READ)?;
            let hears = seq.create_port("ports", Caps::WRITE | Caps::NO_EXPORT)?;
            seq.hear_port_changes(hears)?;
            // SAFETY: the handle is open, the name is a C string that outlives the call, and the queue control takes no event (null).
            let queue = unsafe {
                let queue = check(snd_seq_alloc_named_queue(seq.as_ptr(), c"paw".as_ptr()), "making a queue")?;
                let start = snd_seq_control_queue(seq.as_ptr(), queue, SND_SEQ_EVENT_START as c_int, 0, std::ptr::null_mut());
                check(start, "starting the queue")?;
                snd_seq_drain_output(seq.as_ptr());
                queue
            };
            let mut client = Self {
                fds: seq.descriptors(),
                me: seq.id()?,
                ump,
                sink: Sink { seq, queue, started: clock_ns() },
                router: Router::new(ump, port),
                rx: None,
                ports,
            };
            client.refresh();
            Ok(client)
        }

        /// Read the events that wait, and the list of ports again when one
        /// of them tells that the ports changed.
        fn read_events(&mut self) {
            let seq = &mut self.sink.seq;
            seq.set_nonblock(true);
            let mut changed = false;
            while let Some(event) = seq.next_event(self.ump) {
                changed |= event.changes_ports();
            }
            seq.set_nonblock(false);
            if changed {
                self.refresh();
            }
        }
    }

    impl crate::midi_thread::Client for Client {
        type Setting = Consumer<MidiOut>;

        fn set(&mut self, queue: Consumer<MidiOut>) {
            self.rx = Some(queue);
        }

        fn open_own(&mut self, name: String) {
            if self.router.own.iter().any(|(_, known)| *known == name) {
                return;
            }
            if let Ok(port) = self.sink.seq.create_port(&name, Caps::READ | Caps::SUBS_READ) {
                self.router.own.push((port, name));
                self.refresh();
            }
        }

        fn close_own(&mut self, name: &str) {
            let Some(at) = self.router.own.iter().position(|(_, known)| known == name) else {
                return;
            };
            let key = port_key(name);
            self.router.release(key, None, &mut self.sink);
            self.sink.drain();
            self.router.forget(key);
            let (port, _) = self.router.own.remove(at);
            self.sink.seq.delete_port(port);
            self.refresh();
        }

        fn stop(&mut self) {
            self.router.release_all(&mut self.sink);
            self.sink.drain();
        }

        /// Send each message that waits in the queue.
        fn serve(&mut self, events: bool) {
            if events {
                self.read_events();
            }
            let mut sent = false;
            while let Some(message) = self.rx.as_mut().and_then(|rx| rx.pop().ok()) {
                self.router.send(message, &mut self.sink);
                sent = true;
            }
            if sent {
                self.sink.drain();
            }
        }

        fn descriptors(&self) -> &[RawFd] {
            &self.fds
        }

        fn ready(&self) -> bool {
            self.rx.as_ref().is_some_and(|rx| !rx.is_empty())
        }
    }

    /// The client's handle and queue, through which everything leaves.
    struct Sink {
        seq: Seq,
        queue: c_int,
        /// When the queue started, on [`clock_ns`].
        started: u64,
    }

    impl Output for Sink {
        /// Put one message out, scheduled at `at` on [`clock_ns`] when that
        /// is still to come, else at once.
        fn output(&mut self, route: Route, wire: Wire, at: Option<u64>) {
            // The two kinds of event start with the same fields.
            // SAFETY: both are plain C structs and unions of integers (and a
            // pointer, null here): all zeros is a valid value, the empty event.
            let mut ump: snd_seq_ump_event_t = unsafe { std::mem::zeroed() };
            // SAFETY: as above.
            let mut ev: snd_seq_event_t = unsafe { std::mem::zeroed() };
            match wire {
                Wire::Ump(words) if route.ump => {
                    ump.flags = EVENT_UMP;
                    ump.__bindgen_anon_1.ump = [words[0], words[1], 0, 0];
                }
                Wire::Ump(_) => return,
                Wire::Midi1(bytes, _) if bytes[0] >= 0xF0 => {
                    let (type_, data) = match bytes[0] {
                        0xF8 => (SND_SEQ_EVENT_CLOCK, empty()),
                        0xFA => (SND_SEQ_EVENT_START, empty()),
                        0xFB => (SND_SEQ_EVENT_CONTINUE, empty()),
                        0xFC => (SND_SEQ_EVENT_STOP, empty()),
                        0xF2 => (
                            SND_SEQ_EVENT_SONGPOS,
                            control(0, 0, bytes[1] as i32 | (bytes[2] as i32) << 7),
                        ),
                        _ => return,
                    };
                    ev.type_ = type_ as u8;
                    ev.data = data;
                }
                Wire::Midi1(bytes, _) => {
                    let ch = bytes[0] & 15;
                    let (type_, data) = match bytes[0] & 0xF0 {
                        0x90 => (SND_SEQ_EVENT_NOTEON, note(ch, bytes[1], bytes[2])),
                        0x80 => (SND_SEQ_EVENT_NOTEOFF, note(ch, bytes[1], 0)),
                        0xA0 => (SND_SEQ_EVENT_KEYPRESS, note(ch, bytes[1], bytes[2])),
                        0xB0 => (
                            SND_SEQ_EVENT_CONTROLLER,
                            control(ch, bytes[1] as u32, bytes[2] as i32),
                        ),
                        0xC0 => (SND_SEQ_EVENT_PGMCHANGE, control(ch, 0, bytes[1] as i32)),
                        0xD0 => (SND_SEQ_EVENT_CHANPRESS, control(ch, 0, bytes[1] as i32)),
                        0xE0 => (
                            SND_SEQ_EVENT_PITCHBEND,
                            control(ch, 0, (bytes[1] as i32 | (bytes[2] as i32) << 7) - 8192),
                        ),
                        _ => return,
                    };
                    ev.type_ = type_ as u8;
                    ev.data = data;
                }
            }
            // A port of ours sends to its subscribers, whoever they are.
            let (client, port) = match route.dest {
                Dest::Subscribers => (SUBSCRIBERS, UNKNOWN),
                Dest::Port((client, port)) => (client as u8, port as u8),
            };
            let (flags, queue, time) = match queue_time(at, clock_ns(), self.started) {
                Some(from_start) => {
                    let time = snd_seq_timestamp_t {
                        time: snd_seq_real_time_t {
                            tv_sec: (from_start / 1_000_000_000) as u32,
                            tv_nsec: (from_start % 1_000_000_000) as u32,
                        },
                    };
                    (TIME_STAMP_REAL, self.queue as u8, time)
                }
                None => (
                    0,
                    QUEUE_DIRECT,
                    snd_seq_timestamp_t {
                        time: snd_seq_real_time_t {
                            tv_sec: 0,
                            tv_nsec: 0,
                        },
                    },
                ),
            };
            if let Wire::Ump(_) = wire {
                ump.flags |= flags;
                ump.queue = queue;
                ump.time = time;
                ump.source.port = route.source as u8;
                ump.dest.client = client;
                ump.dest.port = port;
                // SAFETY: the handle is open, and `ump` a whole event that
                // the call only reads.
                unsafe { snd_seq_ump_event_output(self.seq.as_ptr(), &raw mut ump) };
            } else {
                ev.flags = flags;
                ev.queue = queue;
                ev.time = time;
                ev.source.port = route.source as u8;
                ev.dest.client = client;
                ev.dest.port = port;
                // SAFETY: as above, for `ev`.
                unsafe { snd_seq_event_output(self.seq.as_ptr(), &raw mut ev) };
            }
        }
    }

    impl Sink {
        fn drain(&self) {
            // SAFETY: the handle is open.
            unsafe {
                snd_seq_drain_output(self.seq.as_ptr());
            }
        }
    }

    impl Client {
        /// List the ports that can be written to now, and ours.
        fn refresh(&mut self) {
            let found: Vec<crate::alsa::Port> = self
                .sink
                .seq
                .ports()
                .into_iter()
                .filter(|port| port.offers(Caps::WRITE | Caps::SUBS_WRITE) && port.name != OWN_INPUT)
                .collect();
            self.router.dests = found.iter().map(|port| (port_key(&port.name), (port.addr, port.ump))).collect();
            if let Ok(mut ports) = self.ports.lock() {
                *ports = found
                    .into_iter()
                    .map(|port| PortInfo {
                        id: format!("{}:{}", port.addr.0, port.addr.1),
                        name: port.name,
                        open: true,
                        own: false,
                    })
                    .chain(self.router.own.iter().map(|(port, name)| PortInfo {
                        id: format!("{}:{port}", self.me),
                        name: name.clone(),
                        open: true,
                        own: true,
                    }))
                    .collect();
            }
        }
    }

    fn note(channel: u8, note: u8, velocity: u8) -> snd_seq_event_data_t {
        // SAFETY: a C union of integer structs (and a pointer): all zeros is
        // a valid value, and keeps the bytes past `note` zero.
        let mut data: snd_seq_event_data_t = unsafe { std::mem::zeroed() };
        data.note = snd_seq_ev_note_t {
            channel,
            note,
            velocity,
            off_velocity: 0,
            duration: 0,
        };
        data
    }

    fn empty() -> snd_seq_event_data_t {
        // SAFETY: as in `note`.
        unsafe { std::mem::zeroed() }
    }

    fn control(channel: u8, param: u32, value: i32) -> snd_seq_event_data_t {
        // SAFETY: as in `note`.
        let mut data: snd_seq_event_data_t = unsafe { std::mem::zeroed() };
        data.control = snd_seq_ev_ctrl_t {
            channel,
            unused: [0; 3],
            param,
            value,
        };
        data
    }
}

#[cfg(not(feature = "midi"))]
mod imp {
    use std::os::fd::RawFd;

    use super::*;

    /// No client: a build without MIDI makes none.
    pub(super) enum Client {}

    impl Client {
        pub(super) fn open(_: Arc<Mutex<Vec<PortInfo>>>) -> Result<Self> {
            anyhow::bail!("built without MIDI support")
        }
    }

    impl crate::midi_thread::Client for Client {
        type Setting = Consumer<MidiOut>;

        fn open_own(&mut self, _: String) {
            match *self {}
        }
        fn close_own(&mut self, _: &str) {
            match *self {}
        }
        fn set(&mut self, _: Consumer<MidiOut>) {
            match *self {}
        }
        fn stop(&mut self) {
            match *self {}
        }
        fn serve(&mut self, _: bool) {
            match *self {}
        }
        fn descriptors(&self) -> &[RawFd] {
            match *self {}
        }
    }
}
