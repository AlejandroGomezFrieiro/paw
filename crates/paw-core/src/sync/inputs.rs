//! The audio input, the MIDI input and the MIDI output of each slot, for
//! the parts that changed, and for the parts that start or stop playing
//! the MIDI keyboard as if they were monitored.

use std::collections::{BTreeSet, HashMap, HashSet};

use paw_engine::{Msg, PartSlot};
use paw_types::midi_form::Form;

use super::domains::{Domain, Turn};
use crate::model::graph::Role;
use crate::model::{Id, Part};

/// A part's audio input as last sent ([`paw_engine::Msg::SetInput`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct InputSent {
    first: usize,
    channels: usize,
    monitor: bool,
    armed: bool,
}

/// The MIDI port's key and channel a part takes, as last sent; port 0 for
/// none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct MidiInSent {
    port: u32,
    channel: u8,
}

/// The MIDI port a part sends to, as last sent; port 0 for none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct MidiOutSent {
    port: u32,
    channel: u8,
    form: Form,
}

/// What the engine was last sent of the inputs and the MIDI output of one
/// part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sent {
    audio: Option<InputSent>,
    midi_in: MidiInSent,
    midi_out: MidiOutSent,
}

/// The domain of the inputs.
#[derive(Default)]
pub(super) struct Inputs {
    sent: HashMap<Id, Sent>,
    /// The parts that are armed.
    armed: HashSet<Id>,
    /// The part that plays the MIDI keyboard as if it were monitored, as
    /// last sent.
    follows: Option<Id>,
}

impl Domain for Inputs {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let graph = turn.graph;
        for &(part, _, slot) in &turn.told.unslotted {
            // Notes it left sounding on its MIDI output port end there.
            if self.sent.remove(&part).is_some_and(|sent| sent.midi_out.port != 0) {
                turn.removals.push(Msg::SetMidiOutput { part: slot, port: 0, channel: 0, form: Form::Auto });
            }
        }
        for part in graph.removed() {
            self.armed.remove(part);
        }
        let mut due: BTreeSet<Id> = graph.changed().iter().chain(&turn.told.fresh).copied().collect();
        for id in &due {
            if graph.part(*id).is_some_and(|p| p.armed) {
                self.armed.insert(*id);
            } else {
                self.armed.remove(id);
            }
        }
        // The selected part plays the MIDI keyboard while no part is
        // armed; step input's part plays it always.
        let follows = turn.asked.follow.part(!self.armed.is_empty());
        if follows != self.follows {
            due.extend(self.follows);
            due.extend(follows);
            self.follows = follows;
        }
        for id in due {
            let (Some(&slot), Some(part)) = (turn.map.parts.get(&id), graph.part(id)) else { continue };
            let sent = self.sent.entry(id).or_default();
            reconcile(sent, part, slot, follows, turn.send);
        }
    }
}

/// Send the inputs and the MIDI output of `part`, in `slot`, that differ
/// from `sent`. `follows` is the part that plays the MIDI keyboard as if
/// it were monitored.
fn reconcile(sent: &mut Sent, part: &Part, slot: PartSlot, follows: Option<Id>, send: &mut dyn FnMut(Msg)) {
    let (first, channels) = part.input.map_or((0, 0), |i| (usize::from(i.first), usize::from(i.count)));
    // An armed part is always heard, so that what is recorded is what
    // the player hears; the monitor switch is for hearing it otherwise.
    let followed = follows == Some(part.id()) && channels == 0 && part.role() != Some(Role::Master);
    let input = InputSent { first, channels, monitor: part.armed || part.monitor || followed, armed: part.armed };
    if sent.audio != Some(input) {
        sent.audio = Some(input);
        send(Msg::SetInput { part: slot, first, channels, monitor: input.monitor, armed: input.armed });
    }
    let midi = part.midi_input.as_ref().map_or(MidiInSent::default(), |m| MidiInSent {
        port: m.port.as_deref().map_or(0, paw_engine::midi::port_key),
        channel: m.channel.unwrap_or(0),
    });
    if sent.midi_in != midi {
        sent.midi_in = midi;
        send(Msg::SetMidiInput { part: slot, port: midi.port, channel: midi.channel });
    }
    let out = part.midi_output().map_or(MidiOutSent::default(), |m| MidiOutSent {
        port: paw_engine::midi::port_key(&m.port),
        channel: m.channel.unwrap_or(0),
        form: m.engine_form(),
    });
    if sent.midi_out != out {
        sent.midi_out = out;
        send(Msg::SetMidiOutput { part: slot, port: out.port, channel: out.channel, form: out.form });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The monitor switch of each [`Msg::SetInput`] that one reconcile of
    /// part 4 in slot 2 sends.
    fn check(sent: &mut Sent, part: &Part, follows: Option<Id>) -> Vec<bool> {
        let mut got = Vec::new();
        reconcile(sent, part, PartSlot(2), follows, &mut |m| {
            if let Msg::SetInput { part: PartSlot(2), monitor, .. } = m {
                got.push(monitor);
            }
        });
        got
    }

    #[test]
    fn a_part_that_follows_the_keyboard_is_monitored_and_sent_again_only_on_a_change() {
        let part = Part::new(4);
        let mut sent = Sent::default();
        assert_eq!(check(&mut sent, &part, None), [false], "a new slot hears its input once");
        assert_eq!(check(&mut sent, &part, None), Vec::<bool>::new(), "no change, no message");
        assert_eq!(check(&mut sent, &part, Some(4)), [true], "it follows the keyboard");
    }
}
