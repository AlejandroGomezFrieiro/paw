//! The ALSA sequencer, as the MIDI input (`midi`) and the MIDI output
//! (`midi_out`) both use it: a client's handle, its ports, the ports of the
//! other clients, and the events that it reads. Also the values that the
//! headers define as macros, which the bindings leave out.
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::ffi::{CStr, CString, c_char, c_int};
use std::os::fd::RawFd;

use alsa_sys::*;
use anyhow::{Context, Result};
use bitflags::bitflags;

bitflags! {
    /// What a port can do (`SND_SEQ_PORT_CAP_*`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Caps: u32 {
        const READ = 1 << 0;
        const WRITE = 1 << 1;
        const SUBS_READ = 1 << 5;
        const SUBS_WRITE = 1 << 6;
        const NO_EXPORT = 1 << 7;
    }

    /// What a port is (`SND_SEQ_PORT_TYPE_*`).
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub struct PortType: u32 {
        const MIDI_GENERIC = 1 << 1;
        const APPLICATION = 1 << 20;
    }
}

/// `SND_SEQ_OPEN_OUTPUT`.
pub(crate) const OPEN_OUTPUT: c_int = 1;
/// `SND_SEQ_OPEN_INPUT`.
pub(crate) const OPEN_INPUT: c_int = 2;
/// `SND_SEQ_OPEN_DUPLEX`.
pub(crate) const OPEN_DUPLEX: c_int = OPEN_OUTPUT | OPEN_INPUT;
/// `SND_SEQ_NONBLOCK`.
const NONBLOCK: c_int = 1;
/// Set on an event that carries a Universal MIDI Packet.
pub(crate) const EVENT_UMP: u8 = 1 << 5;
/// `SND_SEQ_CLIENT_MIDI_2_0`.
const MIDI_2_0: c_int = 2;
/// The sequencer's own client, and its announce port.
const SYSTEM_CLIENT: c_int = 0;
const SYSTEM_ANNOUNCE: c_int = 1;

/// A port of some client: its client and port numbers.
pub(crate) type Addr = (i32, i32);

/// Fail with `what` when an ALSA call gives an error code.
pub(crate) fn check(code: c_int, what: &str) -> Result<c_int> {
    if code < 0 {
        anyhow::bail!("{what}: ALSA error {code}");
    }
    Ok(code)
}

/// A client of the sequencer, closed when dropped.
pub(crate) struct Seq(*mut snd_seq_t);

// SAFETY: an ALSA sequencer handle may be used from any thread, one at a time. `Seq` is not `Sync` and not `Clone`: it is made on the thread that starts a client, then moved whole into the client's thread, the only one that uses it from then on.
unsafe impl Send for Seq {}

impl Drop for Seq {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `snd_seq_open`, and this is its one owner, so it is closed once.
        unsafe {
            snd_seq_close(self.0);
        }
    }
}

/// A port of another client, as the sequencer lists it.
pub(crate) struct Port {
    pub addr: Addr,
    /// `client name: port name`.
    pub name: String,
    /// The name of its client alone.
    pub client: String,
    pub caps: Caps,
    /// Whether its client speaks MIDI 2.0.
    pub ump: bool,
}

impl Port {
    /// Whether others can subscribe to the port for `caps` (`READ` to hear
    /// it, `WRITE` to send to it), and it is not private.
    pub(crate) fn offers(&self, caps: Caps) -> bool {
        self.caps.contains(caps) && !self.caps.contains(Caps::NO_EXPORT)
    }
}

/// An event of either kind, copied out of the sequencer.
pub(crate) struct Event {
    pub type_: u32,
    pub flags: u8,
    pub source: snd_seq_addr_t,
    pub dest: snd_seq_addr_t,
    /// The packet, for an event with [`EVENT_UMP`].
    pub words: [u32; 4],
    pub data: snd_seq_event_data_t,
}

impl Event {
    /// Whether the event tells that a port came, went, or lost a
    /// subscriber: the list of ports is then read again.
    pub(crate) fn changes_ports(&self) -> bool {
        self.flags & EVENT_UMP == 0
            && matches!(
                self.type_,
                SND_SEQ_EVENT_PORT_START
                    | SND_SEQ_EVENT_PORT_EXIT
                    | SND_SEQ_EVENT_CLIENT_EXIT
                    | SND_SEQ_EVENT_PORT_UNSUBSCRIBED
            )
    }
}

/// A copy of a C string that ALSA gives, or `?` for none.
///
/// # Safety
///
/// `ptr` is null or a C string that stays valid for the call.
unsafe fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return "?".to_string();
    }
    // SAFETY: the caller gives a live C string.
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}

impl Seq {
    /// Open a client of the sequencer for `mode`, as `name`, and ask for
    /// MIDI 2.0. The answer holds the client and whether it speaks MIDI
    /// 2.0: then the sequencer hands over and takes Universal MIDI Packets,
    /// and turns what MIDI 1.0 devices send into them. An older system
    /// refuses, and the client speaks MIDI 1.0. A client that reads
    /// events opens with `nonblock`, so that a read never waits.
    pub(crate) fn open(name: &CStr, mode: c_int, nonblock: bool) -> Result<(Self, bool)> {
        let mut handle = std::ptr::null_mut();
        let flags = if nonblock { NONBLOCK } else { 0 };
        // SAFETY: `handle` is a live out-pointer and the name a C string.
        let opened = unsafe { snd_seq_open(&raw mut handle, c"default".as_ptr(), mode, flags) };
        check(opened, "opening the sequencer")?;
        let seq = Self(handle);
        // SAFETY: `seq` holds an open handle, and `name` is a C string that outlives the call, which only reads it.
        check(unsafe { snd_seq_set_client_name(seq.0, name.as_ptr()) }, "naming the client")?;
        // SAFETY: the handle is open.
        let ump = unsafe { snd_seq_set_client_midi_version(seq.0, MIDI_2_0) } >= 0;
        Ok((seq, ump))
    }

    pub(crate) fn as_ptr(&self) -> *mut snd_seq_t {
        self.0
    }

    /// Make the reads and writes of the client wait, or not.
    pub(crate) fn set_nonblock(&self, nonblock: bool) {
        // SAFETY: the handle is open.
        unsafe {
            snd_seq_nonblock(self.0, c_int::from(nonblock));
        }
    }

    /// The number of this client.
    pub(crate) fn id(&self) -> Result<i32> {
        // SAFETY: the handle is open.
        check(unsafe { snd_seq_client_id(self.0) }, "asking the client's id")
    }

    /// Make a port of this client by `name`, able to do `caps`.
    pub(crate) fn create_port(&self, name: &str, caps: Caps) -> Result<i32> {
        let text = CString::new(name).context("a port's name has a NUL")?;
        // SAFETY: the handle is open, and `text` is a C string that outlives the call.
        let port = unsafe {
            snd_seq_create_simple_port(
                self.0,
                text.as_ptr(),
                caps.bits(),
                (PortType::MIDI_GENERIC | PortType::APPLICATION).bits(),
            )
        };
        check(port, "making a port")
    }

    /// Take away a port of this client.
    pub(crate) fn delete_port(&self, port: i32) {
        // SAFETY: the handle is open; a port number that is not this client's is an error code, not UB.
        unsafe {
            snd_seq_delete_simple_port(self.0, port);
        }
    }

    /// Let `port` of this client hear about the ports that come and go.
    pub(crate) fn hear_port_changes(&self, port: i32) -> Result<()> {
        // SAFETY: the handle is open.
        let connected = unsafe { snd_seq_connect_from(self.0, port, SYSTEM_CLIENT, SYSTEM_ANNOUNCE) };
        check(connected, "listening for ports").map(drop)
    }

    /// The descriptors that become readable when an event is waiting. They
    /// stay open while the client does.
    pub(crate) fn descriptors(&self) -> Vec<RawFd> {
        // SAFETY: the handle is open.
        let count = unsafe { snd_seq_poll_descriptors_count(self.0, libc::POLLIN) }.max(0);
        let mut fds = vec![libc::pollfd { fd: -1, events: 0, revents: 0 }; count as usize];
        // SAFETY: the handle is open, and `fds` has room for the `count` entries that it may write; ALSA's `pollfd` is the C `struct pollfd`, as `libc::pollfd` is.
        let filled = unsafe { snd_seq_poll_descriptors(self.0, fds.as_mut_ptr().cast(), count as u32, libc::POLLIN) };
        fds.truncate(filled.max(0) as usize);
        fds.into_iter().map(|fd| fd.fd).collect()
    }

    /// Every port of the other clients, apart from the sequencer's own.
    pub(crate) fn ports(&self) -> Vec<Port> {
        let mut found = Vec::new();
        let me = self.id().unwrap_or(SYSTEM_CLIENT);
        // SAFETY: the handle is open. `client` and `port` are used only after their `malloc` succeeded, and each is freed once, on every way out after that. The names read from them are copied before they are freed.
        unsafe {
            let mut client = std::ptr::null_mut();
            let mut port = std::ptr::null_mut();
            if snd_seq_client_info_malloc(&raw mut client) < 0 {
                return found;
            }
            if snd_seq_port_info_malloc(&raw mut port) < 0 {
                snd_seq_client_info_free(client);
                return found;
            }
            snd_seq_client_info_set_client(client, -1);
            while snd_seq_query_next_client(self.0, client) >= 0 {
                let id = snd_seq_client_info_get_client(client);
                if id == SYSTEM_CLIENT || id == me {
                    continue;
                }
                let client_name = text(snd_seq_client_info_get_name(client));
                let ump = snd_seq_client_info_get_midi_version(client) > 0;
                snd_seq_port_info_set_client(port, id);
                snd_seq_port_info_set_port(port, -1);
                while snd_seq_query_next_port(self.0, port) >= 0 {
                    found.push(Port {
                        addr: (id, snd_seq_port_info_get_port(port)),
                        name: format!("{client_name}: {}", text(snd_seq_port_info_get_name(port))),
                        client: client_name.clone(),
                        caps: Caps::from_bits_retain(snd_seq_port_info_get_capability(port)),
                        ump,
                    });
                }
            }
            snd_seq_port_info_free(port);
            snd_seq_client_info_free(client);
        }
        found
    }

    /// The next event that is waiting, copied out of the sequencer's
    /// buffer, or `None` when there is none or it cannot be read. It reads
    /// packets when the client speaks MIDI 2.0 (`ump`). It waits for an
    /// event unless the client does not wait ([`Seq::set_nonblock`]).
    pub(crate) fn next_event(&mut self, ump: bool) -> Option<Event> {
        // SAFETY: the handle is open.
        if unsafe { snd_seq_event_input_pending(self.0, 1) } <= 0 {
            return None;
        }
        if ump {
            let mut ev: *mut snd_seq_ump_event_t = std::ptr::null_mut();
            // SAFETY: the handle is open and `ev` a live out-pointer.
            if unsafe { snd_seq_ump_event_input(self.0, &raw mut ev) } < 0 || ev.is_null() {
                return None;
            }
            // SAFETY: the sequencer points `ev` at an event in its own buffer, valid until the next input call, and it is copied out here at once.
            let ev = unsafe { &*ev };
            // SAFETY: both fields of the union are plain integers (and a pointer that is not followed), so any bits are valid.
            let (words, data) = unsafe { (ev.__bindgen_anon_1.ump, ev.__bindgen_anon_1.data) };
            Some(Event { type_: u32::from(ev.type_), flags: ev.flags, source: ev.source, dest: ev.dest, words, data })
        } else {
            let mut ev: *mut snd_seq_event_t = std::ptr::null_mut();
            // SAFETY: the handle is open and `ev` a live out-pointer.
            if unsafe { snd_seq_event_input(self.0, &raw mut ev) } < 0 || ev.is_null() {
                return None;
            }
            // SAFETY: as for the packet above: an event in the sequencer's buffer, copied out before the next input call.
            let ev = unsafe { &*ev };
            Some(Event {
                type_: u32::from(ev.type_),
                flags: ev.flags,
                source: ev.source,
                dest: ev.dest,
                words: [0; 4],
                data: ev.data,
            })
        }
    }
}
