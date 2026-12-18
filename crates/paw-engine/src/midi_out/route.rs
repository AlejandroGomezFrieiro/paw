//! paw's part of the MIDI output, apart from the sequencer: which port a
//! message goes to, in which form, when, and which notes each route has
//! left sounding.

use std::collections::{BTreeMap, HashMap};

use paw_types::{EventKind, midi_form::{Converter, Form, Wire}};

use super::{Message, MidiOut};
#[cfg(test)]
use super::ClockMessage;
use crate::midi::port_key;

/// When a message stamped `at` on [`clock_ns`] leaves: nanoseconds from
/// `started`, when the sequencer queue started, while the stamp is still
/// to come at `now`; `None` for at once, when it has no stamp or its time
/// has come.
pub(super) fn queue_time(at: Option<u64>, now: u64, started: u64) -> Option<u64> {
    at.filter(|at| *at > now)
        .map(|at| at.saturating_sub(started))
}

/// A port of some client of the sequencer: its client and port numbers.
pub(super) type Addr = (i32, i32);

/// Where a port's messages go to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Dest {
    /// Every subscriber of the source port: a port of our own.
    Subscribers,
    /// One port of another program.
    Port(Addr),
}

/// Where a port's messages go: from which of our ports, to where, and
/// whether as packets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Route {
    pub(super) source: i32,
    pub(super) dest: Dest,
    pub(super) ump: bool,
}

/// What puts the messages out: the sequencer, or a spy in the tests.
pub(super) trait Output {
    /// Put one message out on `route`, scheduled at `at` on [`clock_ns`],
    /// or at once with `None`.
    fn output(&mut self, route: Route, wire: Wire, at: Option<u64>);
}

/// paw's part of the output, apart from the sequencer: which port a
/// message goes to, in which form, and which notes each route has left
/// sounding.
pub(super) struct Router {
    /// Whether our client speaks MIDI 2.0, and so can send packets.
    ump: bool,
    /// The port that messages to other programs' ports are sent from.
    port: i32,
    /// Ports of our own that others read from: number and name.
    pub(super) own: Vec<(i32, String)>,
    /// Other programs' ports, by key, and whether each takes packets.
    pub(super) dests: HashMap<u32, (Addr, bool)>,
    /// What each route to a port sends, by port key and form, and the
    /// notes it has left sounding there.
    converters: BTreeMap<(u32, Form), Converter>,
}

impl Router {
    pub(super) fn new(ump: bool, port: i32) -> Self {
        Self {
            ump,
            port,
            own: Vec::new(),
            dests: HashMap::new(),
            converters: BTreeMap::new(),
        }
    }

    /// Where a port's messages go from, and to: one of ours sends to its
    /// subscribers, another program's is sent to from our output port.
    /// And whether packets can go there: to our own ports when we speak
    /// MIDI 2.0 (the sequencer turns them into MIDI 1.0 for a subscriber
    /// that does not), to another program's when it does too.
    pub(super) fn route(&self, key: u32) -> Option<Route> {
        if let Some((port, _)) = self.own.iter().find(|(_, name)| port_key(name) == key) {
            return Some(Route {
                source: *port,
                dest: Dest::Subscribers,
                ump: self.ump,
            });
        }
        let (addr, ump) = *self.dests.get(&key)?;
        Some(Route {
            source: self.port,
            dest: Dest::Port(addr),
            ump: self.ump && ump,
        })
    }

    /// Put a message out in its route's form. A message to a port that
    /// is not there is dropped.
    pub(super) fn send(&mut self, message: MidiOut, out: &mut impl Output) {
        let Some(route) = self.route(message.port) else {
            return;
        };
        let (form, kind) = match message.message {
            Message::Clock(clock) => return out.output(route, clock.wire(), Some(message.at)),
            Message::Event { kind: EventKind::AllNotesOff, .. } => {
                return self.release(message.port, Some(message.at), out);
            }
            Message::Event { form, kind } => (form, kind),
        };
        let converter = self
            .converters
            .entry((message.port, form))
            .or_insert_with(|| Converter::new(form, route.ump));
        // The port's program changed its mind about packets: what the
        // old way left sounding is ended that way first.
        if converter.ump() != route.ump {
            converter.release(&mut |wire| out.output(route, wire, None));
            *converter = Converter::new(form, route.ump);
        }
        converter.convert(kind, &mut |wire| out.output(route, wire, Some(message.at)));
    }

    /// End every note held on a port, at a time or now, with an All
    /// Notes Off on each channel that had one. Where the port is gone,
    /// the notes are forgotten.
    pub(super) fn release(&mut self, key: u32, at: Option<u64>, out: &mut impl Output) {
        let route = self.route(key);
        for ((port, _), converter) in self.converters.iter_mut() {
            if *port != key {
                continue;
            }
            match route {
                Some(route) => converter.release(&mut |wire| out.output(route, wire, at)),
                None => converter.release(&mut |_| {}),
            }
        }
    }

    /// End every note on every port, now.
    pub(super) fn release_all(&mut self, out: &mut impl Output) {
        let mut keys: Vec<u32> = self.converters.keys().map(|(key, _)| *key).collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            self.release(key, None, out);
        }
    }

    /// Forget the routes to a port that is taken away.
    pub(super) fn forget(&mut self, key: u32) {
        self.converters.retain(|(port, _), _| *port != key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stamp `at` at `now`, on a queue that started at 1 000 ns.
    fn check(at: Option<u64>, now: u64, expected: Option<u64>) {
        assert_eq!(queue_time(at, now, 1_000), expected, "stamp {at:?} at {now}");
    }

    #[test]
    fn a_message_is_queued_for_its_stamp_or_sent_at_once() {
        // Still to come: queued for its stamp, from the queue's start.
        check(Some(5_000), 4_000, Some(4_000));
        check(Some(4_001), 4_000, Some(3_001));
        // Its time has come or gone, or it has no stamp: at once.
        check(Some(4_000), 4_000, None);
        check(Some(2_000), 4_000, None);
        check(None, 4_000, None);
    }

    /// A spy in place of the sequencer: each message put out, in order.
    #[derive(Default)]
    struct Sent(Vec<(Route, Wire, Option<u64>)>);

    impl Output for Sent {
        fn output(&mut self, route: Route, wire: Wire, at: Option<u64>) {
            self.0.push((route, wire, at));
        }
    }

    /// Another program's port, "Synth: in", at 130:0, and one of ours,
    /// "Loop", our port 5. Our client sends from port 0 and speaks MIDI
    /// 1.0, so each message is plain bytes.
    const SYNTH: Addr = (130, 0);
    fn router() -> Router {
        let mut router = Router::new(false, 0);
        router.own.push((5, "Loop".to_string()));
        router.dests.insert(port_key("Synth: in"), (SYNTH, false));
        router
    }

    fn message(port: &str, form: Form, at: u64, kind: EventKind) -> MidiOut {
        MidiOut { at, port: port_key(port), message: Message::Event { form, kind } }
    }

    fn on(key: u8) -> EventKind {
        EventKind::NoteOn { key, vel: 0.8, ch: 0, attr: paw_types::Attr::NONE }
    }

    /// Where each note-on went, on which channel, and its key.
    fn note_ons(sent: &Sent) -> Vec<(Dest, u8, u8)> {
        sent.0
            .iter()
            .filter_map(|(route, wire, _)| match *wire {
                Wire::Midi1([status, key, velocity], 3) if status & 0xF0 == 0x90 && velocity > 0 => {
                    Some((route.dest, status & 15, key))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_message_goes_to_the_port_it_names_in_the_form_of_its_route() {
        let (mut router, mut sent) = (router(), Sent::default());
        for key in [60, 64, 67] {
            router.send(message("Synth: in", Form::Mpe(3), 1_000, on(key)), &mut sent);
        }
        router.send(message("Loop", Form::Auto, 2_000, on(72)), &mut sent);
        let before = sent.0.len();
        router.send(message("Gone: in", Form::Auto, 3_000, on(48)), &mut sent);

        assert_eq!(sent.0.len(), before, "a port that is not there is sent nothing");
        assert_eq!(
            note_ons(&sent),
            [
                (Dest::Port(SYNTH), 1, 60),
                (Dest::Port(SYNTH), 2, 64),
                (Dest::Port(SYNTH), 3, 67),
                (Dest::Subscribers, 0, 72),
            ],
            "the chord across the zone's channels at the synth, the note as it was to our port"
        );
        let froms: Vec<(Dest, i32, Option<u64>)> =
            sent.0.iter().map(|(route, _, at)| (route.dest, route.source, *at)).collect();
        assert!(
            froms.iter().all(|from| matches!(
                from,
                (Dest::Port(SYNTH), 0, Some(1_000)) | (Dest::Subscribers, 5, Some(2_000))
            )),
            "from our output port to the synth, from our own port to its subscribers, each at its stamp: {froms:?}"
        );
    }

    #[test]
    fn all_notes_off_ends_the_notes_of_each_form_of_a_port_in_the_order_of_the_forms() {
        let forms = [Form::Auto, Form::Plain, Form::Cc14, Form::Mpe(3)];
        for run in 0..16 {
            let (mut router, mut sent) = (router(), Sent::default());
            for (key, form) in (60..).zip(forms) {
                router.send(message("Synth: in", form, 1_000, on(key)), &mut sent);
            }
            sent.0.clear();
            router.send(message("Synth: in", Form::Auto, 9_000, EventKind::AllNotesOff), &mut sent);
            let ended: Vec<u8> = sent
                .0
                .iter()
                .filter_map(|(_, wire, _)| match *wire {
                    Wire::Midi1([status, key, 0], 3) if status & 0xF0 == 0x80 => Some(key),
                    _ => None,
                })
                .collect();
            assert_eq!(ended, [60, 61, 62, 63], "run {run}");
        }
    }

    #[test]
    fn all_notes_off_ends_the_notes_of_its_port_and_a_stop_ends_the_rest() {
        let (mut router, mut sent) = (router(), Sent::default());
        router.send(message("Synth: in", Form::Auto, 1_000, on(60)), &mut sent);
        router.send(message("Loop", Form::Auto, 1_000, on(62)), &mut sent);

        sent.0.clear();
        router.send(message("Synth: in", Form::Auto, 9_000, EventKind::AllNotesOff), &mut sent);
        let ended: Vec<(Dest, Wire, Option<u64>)> =
            sent.0.iter().map(|(route, wire, at)| (route.dest, *wire, *at)).collect();
        assert_eq!(
            ended,
            [
                (Dest::Port(SYNTH), Wire::Midi1([0x80, 60, 0], 3), Some(9_000)),
                (Dest::Port(SYNTH), Wire::Midi1([0xB0, 123, 0], 3), Some(9_000)),
            ],
            "the synth's note ends at the stamp, and our port's note still sounds"
        );

        sent.0.clear();
        router.release_all(&mut sent);
        let ended: Vec<(Dest, Wire, Option<u64>)> =
            sent.0.iter().map(|(route, wire, at)| (route.dest, *wire, *at)).collect();
        assert_eq!(
            ended,
            [
                (Dest::Subscribers, Wire::Midi1([0x80, 62, 0], 3), None),
                (Dest::Subscribers, Wire::Midi1([0xB0, 123, 0], 3), None),
            ],
            "a stop ends what still sounds, at once"
        );
    }

    #[test]
    fn the_clock_leaves_as_its_bytes_at_its_stamp_and_leaves_the_notes_alone() {
        let (mut router, mut sent) = (Router::new(true, 0), Sent::default());
        router.dests.insert(port_key("Synth: in"), (SYNTH, true));
        router.send(message("Synth: in", Form::Auto, 1_000, on(60)), &mut sent);
        sent.0.clear();
        let clock = [
            ClockMessage::SongPosition(0x3FFF),
            ClockMessage::SongPosition(200),
            ClockMessage::Continue,
            ClockMessage::Tick,
            ClockMessage::Stop,
            ClockMessage::Start,
        ];
        for (at, clock) in (2_000..).zip(clock) {
            router.send(MidiOut { at, port: port_key("Synth: in"), message: Message::Clock(clock) }, &mut sent);
        }
        let out: Vec<(Wire, Option<u64>)> = sent.0.iter().map(|(_, wire, at)| (*wire, *at)).collect();
        assert_eq!(
            out,
            [
                (Wire::Midi1([0xF2, 0x7F, 0x7F], 3), Some(2_000)),
                (Wire::Midi1([0xF2, 0x48, 0x01], 3), Some(2_001)),
                (Wire::Midi1([0xFB, 0, 0], 1), Some(2_002)),
                (Wire::Midi1([0xF8, 0, 0], 1), Some(2_003)),
                (Wire::Midi1([0xFC, 0, 0], 1), Some(2_004)),
                (Wire::Midi1([0xFA, 0, 0], 1), Some(2_005)),
            ],
            "MIDI 1.0 bytes to a port that takes packets too, the position in two 7-bit bytes"
        );
        sent.0.clear();
        router.release_all(&mut sent);
        assert_eq!(sent.0.len(), 2, "the note still sounds after the clock's Stop, until it is ended: {:?}", sent.0);
    }
}
