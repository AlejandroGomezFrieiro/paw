//! MIDI input from hardware and other programs, through the ALSA sequencer.
//!
//! One thread owns a sequencer client with a single input port, subscribes it
//! to the selected source ports (all of them by default, including ones that
//! appear later) and pushes notes straight into the engine's MIDI input queue.
//! PipeWire bridges its MIDI devices to the sequencer, so this sees them too.
//!
//! The client can also make ports of its own for other programs to send to
//! ([`MidiInputs::open_port`]). What arrives at one is told apart by the port
//! it arrived at, whoever sent it.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use paw_types::EventKind;
use rtrb::Producer;

use crate::midi_thread::{ClientThread, Command, Wake};

#[cfg(feature = "midi")]
use paw_types::{Ctl, NoteCtl};
#[cfg(feature = "midi")]
use paw_types::ump;

/// Where MIDI input goes.
#[derive(Default)]
pub struct MidiTarget {
    /// The engine's queue, replaced when the engine restarts. Each message
    /// goes with the [`port_key`] of the port it came from.
    pub engine: Option<Producer<(u32, EventKind)>>,
    /// Told of every message as well, with the [`port_key`] of its port, on
    /// the thread that reads the ports.
    pub tap: Option<Box<dyn FnMut(u32, EventKind) + Send>>,
}

pub type MidiSink = Arc<Mutex<MidiTarget>>;

#[derive(Clone, Debug)]
pub struct PortInfo {
    /// `client:port`, as `aconnect -l` shows it.
    pub id: String,
    /// `client name: port name`.
    pub name: String,
    pub open: bool,
    /// A port of this program's that others send to, made by `open_port`,
    /// and not a source it listens to.
    pub own: bool,
}

/// The running MIDI input thread. Dropping it closes every port.
pub struct MidiInputs(ClientThread<Option<Vec<String>>>);

impl MidiInputs {
    /// Whether this build reads MIDI ports. A build without them (in a
    /// BrowserPod pod, for example) has no ports to tell the user about.
    pub const SUPPORTED: bool = cfg!(feature = "midi");

    /// Start the thread, open to the ports matching `select` from the first
    /// moment, as [`select`](Self::select) takes it: `None` for every port,
    /// and an empty list for none but those of our own.
    pub fn start(sink: MidiSink, select: Option<Vec<String>>) -> Result<Self> {
        let ports = Arc::new(Mutex::new(Vec::new()));
        let client = imp::Client::open(sink, select, ports.clone())?;
        let wake = Arc::new(Wake::new()?);
        Ok(Self(ClientThread::spawn("paw-midi-in", client, ports, wake)?))
    }

    /// Every port that can send MIDI, and whether it is open.
    pub fn ports(&self) -> Vec<PortInfo> {
        self.0.ports()
    }

    /// Open only the ports matching `which` (ids or parts of names), or every
    /// port with `None`. Notes held on a port that closes are released.
    ///
    /// # Errors
    ///
    /// The thread of the input stopped.
    pub fn select(&self, which: Option<Vec<String>>) -> Result<()> {
        self.0.send(Command::Set(which))
    }

    /// Make a port of this program's for other programs to send MIDI to,
    /// shown to them as `paw: <name>`. What arrives there goes with the
    /// [`port_key`] of `name`, and the port is listed among the inputs.
    ///
    /// # Errors
    ///
    /// The thread of the input stopped.
    pub fn open_port(&self, name: &str) -> Result<()> {
        self.0.send(Command::Open(name.to_string()))
    }

    /// Take away a port made by `open_port`; notes held on it are released.
    ///
    /// # Errors
    ///
    /// The thread of the input stopped.
    pub fn close_port(&self, name: &str) -> Result<()> {
        self.0.send(Command::Close(name.to_string()))
    }
}

/// A short number that stands for a port by its name, for the audio thread
/// to tell ports apart by: never 0, which stands for every port. A port keeps
/// its key when it is unplugged and comes back under another number.
pub fn port_key(name: &str) -> u32 {
    // FNV-1a.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash.max(1)
}

/// Send a message into the engine's queue, if there is one, and to the tap.
#[cfg(feature = "midi")]
fn deliver(sink: &MidiSink, port: u32, kind: EventKind) {
    if let Ok(mut guard) = sink.lock() {
        if let Some(tx) = guard.engine.as_mut()
            && tx.push((port, kind)).is_err()
        {
            crate::event::count_dropped();
        }
        if let Some(tap) = guard.tap.as_mut() {
            tap(port, kind);
        }
    }
}

#[cfg(feature = "midi")]
fn wanted(select: &Option<Vec<String>>, port: &PortInfo) -> bool {
    match select {
        None => true,
        Some(list) => list
            .iter()
            .any(|w| port.id == *w || port.name.to_lowercase().contains(&w.to_lowercase())),
    }
}

#[cfg(feature = "midi")]
mod imp {
    #![expect(clippy::cast_lossless, reason = "debt: pay down")]
    #![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
    #![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
    use std::collections::HashMap;
    use std::os::fd::RawFd;

    use alsa_sys::*;

    use super::*;
    use crate::alsa::{Addr, Caps, EVENT_UMP, Event, OPEN_INPUT, Seq};

    /// Stands for this client in the address of one of its own ports, which
    /// no client of the sequencer has as its number.
    const OWN: i32 = -1;

    /// Keys held down per source port and channel, to release when it goes away.
    type Held = HashMap<Addr, [u128; 16]>;
    /// The key of each port by its address, from its name.
    type Keys = HashMap<Addr, u32>;

    /// The sequencer client of the input, on its thread.
    pub(super) struct Client {
        seq: Seq,
        fds: Vec<RawFd>,
        /// Whether the client speaks MIDI 2.0, and so reads packets.
        ump: bool,
        me: Addr,
        sink: MidiSink,
        ports: Arc<Mutex<Vec<PortInfo>>>,
        select: Option<Vec<String>>,
        /// Source ports we are subscribed to.
        open: Vec<Addr>,
        /// Ports of our own that others send to: the port's number and name.
        own: Vec<(i32, String)>,
        held: Held,
        keys: Keys,
    }

    impl Client {
        /// Open the client, with the one port that hears the sources and
        /// the ports that come and go, and subscribe it to the sources that
        /// `select` wants.
        pub(super) fn open(sink: MidiSink, select: Option<Vec<String>>, ports: Arc<Mutex<Vec<PortInfo>>>) -> Result<Self> {
            let (seq, ump) = Seq::open(c"paw", OPEN_INPUT, true)?;
            let port = seq.create_port("input", Caps::WRITE | Caps::SUBS_WRITE)?;
            seq.hear_port_changes(port)?;
            let me = (seq.id()?, port);
            let mut client = Self {
                fds: seq.descriptors(),
                seq,
                ump,
                me,
                sink,
                ports,
                select,
                open: Vec::new(),
                own: Vec::new(),
                held: Held::new(),
                keys: Keys::new(),
            };
            client.refresh();
            Ok(client)
        }
    }

    impl crate::midi_thread::Client for Client {
        type Setting = Option<Vec<String>>;

        fn set(&mut self, which: Option<Vec<String>>) {
            self.select = which;
            self.refresh();
        }

        /// Make a port others can send to.
        fn open_own(&mut self, name: String) {
            if self.own.iter().any(|(_, known)| *known == name) {
                return;
            }
            if let Ok(port) = self.seq.create_port(&name, Caps::WRITE | Caps::SUBS_WRITE) {
                self.keys.insert((OWN, port), port_key(&name));
                self.own.push((port, name));
                self.refresh();
            }
        }

        fn close_own(&mut self, name: &str) {
            let Some(at) = self.own.iter().position(|(_, known)| known == name) else {
                return;
            };
            let (port, _) = self.own.remove(at);
            self.release((OWN, port));
            self.keys.remove(&(OWN, port));
            self.seq.delete_port(port);
            self.refresh();
        }

        fn stop(&mut self) {
            for addr in std::mem::take(&mut self.open) {
                self.release(addr);
            }
            for (port, _) in std::mem::take(&mut self.own) {
                self.release((OWN, port));
            }
        }

        /// Take every event that is waiting.
        fn serve(&mut self, _: bool) {
            let mut changed = false;
            while let Some(event) = self.seq.next_event(self.ump) {
                changed |= event.changes_ports();
                let source = self.source_of(&event);
                let kind = if event.flags & EVENT_UMP != 0 {
                    ump::decode(&event.words).map(|(_, kind)| kind)
                } else {
                    legacy(event.type_, &event.data)
                };
                if let Some(kind) = kind {
                    self.take(source, kind);
                }
            }
            if changed {
                self.refresh();
            }
        }

        fn descriptors(&self) -> &[RawFd] {
            &self.fds
        }
    }

    impl Client {
        /// The port that an event is heard from: what arrives at a port of
        /// our own is that port's, whoever sent it.
        fn source_of(&self, event: &Event) -> Addr {
            let at = event.dest.port as i32;
            if at != self.me.1 && self.own.iter().any(|(port, _)| *port == at) {
                (OWN, at)
            } else {
                (event.source.client as i32, event.source.port as i32)
            }
        }

        /// Pass a message on, remembering which keys are down.
        fn take(&mut self, source: Addr, kind: EventKind) {
            let held = self.held.entry(source).or_insert([0; 16]);
            match kind {
                EventKind::NoteOn { key, ch, .. } => {
                    held[(ch & 15) as usize] |= 1u128 << (key & 127)
                }
                EventKind::NoteOff { key, ch } => {
                    held[(ch & 15) as usize] &= !(1u128 << (key & 127))
                }
                _ => {}
            }
            let port = self.keys.get(&source).copied().unwrap_or(0);
            deliver(&self.sink, port, kind);
        }

        /// Release every note still held on a port that is no longer heard.
        fn release(&mut self, addr: Addr) {
            let port = self.keys.get(&addr).copied().unwrap_or(0);
            if let Some(held) = self.held.remove(&addr) {
                for (ch, mut keys) in held.into_iter().enumerate() {
                    while keys != 0 {
                        let key = keys.trailing_zeros() as u8;
                        keys &= !(1 << key);
                        deliver(&self.sink, port, EventKind::NoteOff { key, ch: ch as u8 });
                    }
                }
            }
        }

        /// Every port that can be read from, with its names. What parts
        /// send out (`midi_out`) would come straight back in to the parts
        /// that sent it, so the ports of that client are left out.
        fn sources(&self) -> Vec<(Addr, PortInfo)> {
            self.seq
                .ports()
                .into_iter()
                .filter(|port| port.offers(Caps::READ | Caps::SUBS_READ) && port.client != crate::midi_out::CLIENT)
                .map(|port| {
                    let info = PortInfo {
                        id: format!("{}:{}", port.addr.0, port.addr.1),
                        name: port.name,
                        open: false,
                        own: false,
                    };
                    (port.addr, info)
                })
                .collect()
        }

        /// List the ports there are now, subscribe to the wanted ones, and
        /// let go of the rest.
        fn refresh(&mut self) {
            let mut found = self.sources();
            let mut keep = Vec::new();
            for (addr, info) in &found {
                self.keys.insert(*addr, port_key(&info.name));
            }
            for (addr, info) in &mut found {
                if !wanted(&self.select, info) {
                    continue;
                }
                // SAFETY: the handle is open; a port that went away is an error code, not UB.
                let ok = self.open.contains(addr)
                    || unsafe { snd_seq_connect_from(self.seq.as_ptr(), self.me.1, addr.0, addr.1) } >= 0;
                if ok {
                    info.open = true;
                    keep.push(*addr);
                }
            }
            let gone: Vec<Addr> = self
                .open
                .iter()
                .filter(|a| !keep.contains(a))
                .copied()
                .collect();
            for addr in gone {
                // SAFETY: the handle is open; a port that went away already is an error code, not UB.
                unsafe {
                    snd_seq_disconnect_from(self.seq.as_ptr(), self.me.1, addr.0, addr.1);
                }
                self.release(addr);
            }
            self.open = keep;
            if let Ok(mut ports) = self.ports.lock() {
                *ports = found.into_iter().map(|(_, info)| info).collect();
                ports.extend(self.own.iter().map(|(port, name)| PortInfo {
                    id: format!("{}:{}", self.me.0, port),
                    name: name.clone(),
                    open: true,
                    own: true,
                }));
            }
        }
    }

    /// A MIDI 1.0 event of the sequencer as the engine's. `data` is the data
    /// of an event of type `type_`, or the result means nothing.
    fn legacy(type_: u32, data: &snd_seq_event_data_t) -> Option<EventKind> {
        Some(match type_ {
            SND_SEQ_EVENT_NOTEON | SND_SEQ_EVENT_NOTEOFF => {
                // SAFETY: the union's `note` holds plain integers: any bits
                // are a valid value.
                let note = unsafe { data.note };
                let (key, ch) = (note.note & 127, note.channel & 15);
                if type_ == SND_SEQ_EVENT_NOTEON && note.velocity > 0 {
                    EventKind::NoteOn {
                        key,
                        vel: ump::velocity7(note.velocity.min(127)),
                        ch,
                        attr: paw_types::Attr::NONE,
                    }
                } else {
                    EventKind::NoteOff { key, ch }
                }
            }
            SND_SEQ_EVENT_KEYPRESS => {
                // SAFETY: as above.
                let note = unsafe { data.note };
                EventKind::NoteControl {
                    key: note.note & 127,
                    ctl: NoteCtl::Pressure,
                    value: ump::unit7(note.velocity.min(127)),
                    ch: note.channel & 15,
                }
            }
            SND_SEQ_EVENT_CONTROLLER
            | SND_SEQ_EVENT_PITCHBEND
            | SND_SEQ_EVENT_CHANPRESS
            | SND_SEQ_EVENT_PGMCHANGE => {
                // SAFETY: the union's `control` holds plain integers: any
                // bits are a valid value.
                let control = unsafe { data.control };
                let ch = control.channel & 15;
                let seven = control.value.clamp(0, 127) as u8;
                match type_ {
                    SND_SEQ_EVENT_CONTROLLER => EventKind::Control {
                        ctl: Ctl::Cc((control.param & 127) as u8),
                        value: ump::unit7(seven),
                        ch,
                    },
                    // The sequencer has the wheel at rest as 0.
                    SND_SEQ_EVENT_PITCHBEND => EventKind::Control {
                        ctl: Ctl::Bend,
                        value: ump::bend14((control.value.clamp(-8192, 8191) + 8192) as u16),
                        ch,
                    },
                    SND_SEQ_EVENT_PGMCHANGE => EventKind::Program {
                        program: seven,
                        bank: None,
                        ch,
                    },
                    _ => EventKind::Control {
                        ctl: Ctl::Pressure,
                        value: ump::unit7(seven),
                        ch,
                    },
                }
            }
            _ => return None,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn note(channel: u8, key: u8, velocity: u8) -> snd_seq_event_data_t {
            snd_seq_event_data_t { note: snd_seq_ev_note { channel, note: key, velocity, off_velocity: 0, duration: 0 } }
        }

        fn control(channel: u8, param: u32, value: i32) -> snd_seq_event_data_t {
            snd_seq_event_data_t { control: snd_seq_ev_ctrl { channel, unused: [0; 3], param, value } }
        }

        /// Each MIDI 1.0 event of the sequencer comes as the same event of
        /// the engine, its seven or fourteen bits widened.
        #[test]
        fn a_midi_1_event_of_the_sequencer_is_the_same_event_of_the_engine() {
            let cases = [
                (SND_SEQ_EVENT_NOTEON, note(6, 114, 96), Some(EventKind::NoteOn { key: 114, vel: ump::velocity7(96), ch: 6, attr: paw_types::Attr::NONE })),
                (SND_SEQ_EVENT_NOTEON, note(6, 114, 0), Some(EventKind::NoteOff { key: 114, ch: 6 })),
                (SND_SEQ_EVENT_NOTEOFF, note(6, 114, 40), Some(EventKind::NoteOff { key: 114, ch: 6 })),
                (SND_SEQ_EVENT_NOTEON, note(17, 200, 255), Some(EventKind::NoteOn { key: 72, vel: 1.0, ch: 1, attr: paw_types::Attr::NONE })),
                (SND_SEQ_EVENT_KEYPRESS, note(2, 60, 127), Some(EventKind::NoteControl { key: 60, ctl: NoteCtl::Pressure, value: 1.0, ch: 2 })),
                (SND_SEQ_EVENT_CONTROLLER, control(6, 64, 127), Some(EventKind::Control { ctl: Ctl::Cc(64), value: 1.0, ch: 6 })),
                (SND_SEQ_EVENT_CONTROLLER, control(6, 74, 0), Some(EventKind::Control { ctl: Ctl::Cc(74), value: 0.0, ch: 6 })),
                (SND_SEQ_EVENT_PITCHBEND, control(6, 0, 8191), Some(EventKind::Control { ctl: Ctl::Bend, value: 1.0, ch: 6 })),
                (SND_SEQ_EVENT_PITCHBEND, control(6, 0, 0), Some(EventKind::Control { ctl: Ctl::Bend, value: 0.0, ch: 6 })),
                (SND_SEQ_EVENT_PITCHBEND, control(6, 0, -9000), Some(EventKind::Control { ctl: Ctl::Bend, value: -1.0, ch: 6 })),
                (SND_SEQ_EVENT_CHANPRESS, control(3, 0, 127), Some(EventKind::Control { ctl: Ctl::Pressure, value: 1.0, ch: 3 })),
                (SND_SEQ_EVENT_PGMCHANGE, control(3, 0, 5), Some(EventKind::Program { program: 5, bank: None, ch: 3 })),
                (SND_SEQ_EVENT_CLOCK, control(0, 0, 0), None),
            ];
            for (type_, data, want) in cases {
                assert_eq!(legacy(type_, &data), want, "an event of type {type_}");
            }
        }
    }
}

#[cfg(not(feature = "midi"))]
mod imp {
    use std::os::fd::RawFd;

    use super::*;

    /// No client: a build without MIDI makes none.
    pub(super) enum Client {}

    impl Client {
        pub(super) fn open(_: MidiSink, _: Option<Vec<String>>, _: Arc<Mutex<Vec<PortInfo>>>) -> Result<Self> {
            anyhow::bail!("built without MIDI input support")
        }
    }

    impl crate::midi_thread::Client for Client {
        type Setting = Option<Vec<String>>;

        fn open_own(&mut self, _: String) {
            match *self {}
        }
        fn close_own(&mut self, _: &str) {
            match *self {}
        }
        fn set(&mut self, _: Option<Vec<String>>) {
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
