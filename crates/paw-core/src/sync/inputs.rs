//! The audio input, the MIDI input and the MIDI output of each slot, for
//! the parts that changed, and for the parts that start or stop playing
//! the MIDI keyboard as if they were monitored. A lane hears its input
//! through the strip that it feeds: each lane feeds the head of its part,
//! so the slot of the part takes the input of its lanes that record
//! (`Part::heard_audio`, `Part::heard_midi`).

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
/// every port. Whether it plays and records that input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct MidiInSent {
    port: u32,
    channel: u8,
    heard: bool,
    armed: bool,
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
    midi_in: Option<MidiInSent>,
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
            if graph.part(*id).is_some_and(|p| p.armed()) {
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
    let audio = part.heard_audio();
    let (first, channels) = audio.map_or((0, 0), |(i, _)| (usize::from(i.first), usize::from(i.count)));
    // An armed lane is always heard, so that what is recorded is what the
    // player hears; the monitor switch is for hearing it otherwise.
    let input = InputSent {
        first,
        channels,
        monitor: audio.is_some_and(|(_, arm)| arm.heard()),
        armed: audio.is_some_and(|(_, arm)| arm.armed),
    };
    if sent.audio != Some(input) {
        sent.audio = Some(input);
        send(Msg::SetInput { part: slot, first, channels, monitor: input.monitor, armed: input.armed });
    }
    let followed = follows == Some(part.id()) && channels == 0 && part.role() != Some(Role::Master);
    let lane = part.heard_midi();
    let port = lane.and_then(|l| l.midi_input());
    let midi = MidiInSent {
        port: port.and_then(|m| m.port.as_deref()).map_or(0, paw_engine::midi::port_key),
        channel: port.and_then(|m| m.channel).unwrap_or(0),
        heard: followed || lane.is_some_and(|l| l.arm.heard()),
        armed: lane.is_some_and(|l| l.arm.armed),
    };
    if sent.midi_in != Some(midi) {
        sent.midi_in = Some(midi);
        send(Msg::SetMidiInput { part: slot, port: midi.port, channel: midi.channel, heard: midi.heard, armed: midi.armed });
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

    /// Whether the slot hears MIDI input, for each [`Msg::SetMidiInput`]
    /// that one reconcile of part 4 in slot 2 sends.
    fn check(sent: &mut Sent, part: &Part, follows: Option<Id>) -> Vec<bool> {
        let mut got = Vec::new();
        reconcile(sent, part, PartSlot(2), follows, &mut |m| {
            if let Msg::SetMidiInput { part: PartSlot(2), heard, .. } = m {
                got.push(heard);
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

    /// The input messages of one reconcile of `part`, as text.
    fn inputs(part: &Part) -> Vec<String> {
        let mut got = Vec::new();
        reconcile(&mut Sent::default(), part, PartSlot(2), None, &mut |m| match m {
            Msg::SetInput { first, channels, monitor, armed, .. } => {
                got.push(format!("audio {first}+{channels} heard={monitor} armed={armed}"));
            }
            Msg::SetMidiInput { port, channel, heard, armed, .. } => {
                got.push(format!("midi {port}:{channel} heard={heard} armed={armed}"));
            }
            _ => {}
        });
        got
    }

    #[test]
    fn the_slot_hears_the_input_of_the_armed_lanes_of_its_part() {
        use crate::model::arm::{LaneInput, Records};
        let mut part = Part::new(4);
        let mut ids = 10..;
        let mut next = || ids.next().unwrap();
        let (audio, _) = part.lane_for(Records::Audio, &mut next);
        audio.arm.input = Some(LaneInput::Audio("3/4".parse().unwrap()));
        audio.arm.armed = true;
        part.lane_for(Records::Midi, &mut next).0.arm.monitor = true;
        assert_eq!(
            inputs(&part),
            ["audio 2+2 heard=true armed=true", "midi 0:0 heard=true armed=false"],
            "the audio lane records its pair, and the MIDI lane only plays"
        );
        part.lane_for(Records::Audio, &mut next).0.arm.armed = false;
        assert_eq!(
            inputs(&part),
            ["audio 2+2 heard=false armed=false", "midi 0:0 heard=true armed=false"],
            "a lane that is neither armed nor monitored is not heard"
        );
    }
}
