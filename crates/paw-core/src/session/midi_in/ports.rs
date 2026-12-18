//! The MIDI ports of the session, in and out: the ports that are open, the
//! ports of paw's own, the choice of ports, and the filter of controls that
//! parts do not get. The glue in `session/midi_in.rs` and
//! `session/midi_out.rs` connects them to the engine.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use paw_engine::midi::{MidiInputs, MidiSink, PortInfo, port_key};
use paw_engine::midi_filter::{Control as FilterControl, MidiFilter, Rule};
use paw_engine::midi_out::{MidiOutQueue, MidiOutputs};
use paw_types::EventKind;
use rtrb::Producer;
use serde::{Deserialize, Serialize};

/// A MIDI port, as `paw.api.midi_inputs` and `midi_outputs` list it:
/// `own` for a port of paw's own, `open` (inputs only) when paw reads it.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "MidiPort")]
pub(crate) struct MidiPortView {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    pub own: bool,
}

/// A control of MIDI input that parts do not get, as a script names it:
/// a key (`note`) or a controller (`cc`), from the port of that name (every
/// port without), on a `channel` from 1 to 16 (every channel without).
#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "MidiFilterRule")]
pub struct FilterRule {
    pub port: Option<String>,
    pub channel: Option<u8>,
    pub note: Option<u8>,
    pub cc: Option<u8>,
}

impl TryFrom<FilterRule> for Rule {
    type Error = anyhow::Error;

    fn try_from(rule: FilterRule) -> Result<Self> {
        let control = match (rule.note, rule.cc) {
            (Some(note), None) if note < 128 => FilterControl::Note(note),
            (None, Some(cc)) if cc < 128 => FilterControl::Cc(cc),
            (Some(_), Some(_)) | (None, None) => {
                bail!("a control of the MIDI input filter is a `note` or a `cc`, one of them")
            }
            _ => bail!("a `note` or a `cc` is from 0 to 127"),
        };
        let channel = match rule.channel {
            None => 0,
            Some(ch @ 1..=16) => ch,
            Some(ch) => bail!("a MIDI channel is from 1 to 16, not {ch}"),
        };
        Ok(Rule {
            port: rule.port.as_deref().map_or(0, port_key),
            channel,
            control,
        })
    }
}

/// MIDI ports, in and out, and the part the input is heard on.
#[derive(Default)]
pub(in crate::session) struct MidiIo {
    /// MIDI input ports, open while a real audio device is.
    inputs: Option<MidiInputs>,
    /// Where the input goes: shared with the input thread.
    sink: MidiSink,
    /// The ports to open, by id or name, or `None` for all of them.
    select: Option<Vec<String>>,
    /// Ports of our own for other programs to send MIDI to.
    own: OwnPorts,
    without_audio: bool,
    /// MIDI output, open when MIDI input is, and ports of our own for other
    /// programs to read from.
    out: Option<MidiOutputs>,
    out_own: OwnPorts,
    /// MIDI ports to list on the null backend, which opens none, so that
    /// scripts and tests can choose among them.
    test_ports: Vec<String>,
    /// The controls of MIDI input that parts do not get, by who set them
    /// (step input, learn), and all of them together as the engine has them.
    filters: BTreeMap<String, Vec<Rule>>,
    filter: MidiFilter,
}

/// A name that a port of paw's own can have.
/// The names of the ports of paw's own of one direction, in the order
/// they were made. They stay through engine restarts.
#[derive(Default)]
struct OwnPorts(Vec<String>);

impl OwnPorts {
    /// Add the port `name`. Gives true when it is new, so that the caller
    /// opens it.
    ///
    /// # Errors
    ///
    /// An empty name, or a name with a zero byte.
    fn add(&mut self, name: &str) -> Result<bool> {
        if name.is_empty() || name.contains('\0') {
            bail!("a MIDI port needs a name");
        }
        let new = !self.0.iter().any(|known| known == name);
        if new {
            self.0.push(name.to_string());
        }
        Ok(new)
    }

    /// Take away the port `name`. Gives true when there was one.
    fn remove(&mut self, name: &str) -> bool {
        let Some(at) = self.0.iter().position(|known| known == name) else {
            return false;
        };
        self.0.remove(at);
        true
    }

    fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }
}

impl MidiIo {
    /// Point MIDI input at the queue of a new engine. Gives the filter that
    /// the new engine must get: a new engine starts with no filter.
    pub(in crate::session) fn connect(&mut self, engine: Option<Producer<(u32, EventKind)>>) -> Option<MidiFilter> {
        if let Ok(mut sink) = self.sink.lock() {
            sink.engine = engine;
        }
        (!self.filter.is_empty()).then(|| self.filter.clone())
    }

    /// Close the ports when the audio device is a silent one (`silent`),
    /// unless MIDI is wanted without audio. Gives whether they are closed.
    pub(in crate::session) fn close_when_silent(&mut self, silent: bool) -> bool {
        if !silent || self.without_audio {
            return false;
        }
        self.inputs = None;
        self.out = None;
        true
    }

    /// Open the input ports when they are not open.
    ///
    /// # Errors
    ///
    /// The ports cannot be read.
    pub(in crate::session) fn open_inputs(&mut self) -> Result<()> {
        if self.inputs.is_some() || !MidiInputs::SUPPORTED {
            return Ok(());
        }
        let midi = MidiInputs::start(self.sink.clone(), self.select.clone())?;
        for name in self.own.iter() {
            midi.open_port(name)?;
        }
        self.inputs = Some(midi);
        Ok(())
    }

    /// Open the output when it is not open. Gives whether it is open, so
    /// that the glue gives it the queue of the engine.
    ///
    /// # Errors
    ///
    /// The ports cannot be written.
    pub(in crate::session) fn open_outputs(&mut self) -> Result<bool> {
        if !MidiOutputs::SUPPORTED {
            return Ok(false);
        }
        if self.out.is_none() {
            let out = MidiOutputs::start()?;
            for name in self.out_own.iter() {
                out.open_port(name)?;
            }
            self.out = Some(out);
        }
        Ok(true)
    }

    /// A new queue for the output of the engine, which the open output
    /// ports send on. None when they are not open.
    ///
    /// # Errors
    ///
    /// The thread of the output stopped.
    pub(in crate::session) fn output_queue(&self) -> Result<Option<MidiOutQueue>> {
        self.out.as_ref().map(MidiOutputs::queue).transpose()
    }

    /// Whether the input ports are open.
    pub(in crate::session) fn is_open(&self) -> bool {
        self.inputs.is_some()
    }

    /// Whether there are ports to watch: open ones, or test ports.
    pub(in crate::session) fn has_ports(&self) -> bool {
        self.inputs.is_some() || !self.test_ports.is_empty()
    }

    /// The input ports, as `paw.midi.inputs()` lists them.
    pub(in crate::session) fn inputs_list(&self) -> Vec<MidiPortView> {
        let ports = match &self.inputs {
            Some(inputs) => inputs.ports(),
            None => {
                let test = self.test_ports.iter().enumerate().map(|(i, name)| PortInfo {
                    id: format!("test:{i}"),
                    name: name.clone(),
                    open: true,
                    own: false,
                });
                // Without a sequencer the ports of our own are still listed,
                // and `midi_inject` plays the part of whoever sends to them.
                let own = self.own.iter().enumerate().map(|(i, name)| PortInfo {
                    id: format!("own:{i}"),
                    name: name.clone(),
                    open: true,
                    own: true,
                });
                test.chain(own).collect()
            }
        };
        ports.into_iter().map(|p| MidiPortView { id: p.id, name: p.name, open: Some(p.open), own: p.own }).collect()
    }

    /// The output ports, as `paw.midi.outputs()` lists them.
    pub(in crate::session) fn outputs_list(&self) -> Vec<MidiPortView> {
        let ports = self.out.as_ref().map(MidiOutputs::ports).unwrap_or_default();
        let mut list: Vec<MidiPortView> =
            ports.into_iter().map(|p| MidiPortView { id: p.id, name: p.name, open: None, own: p.own }).collect();
        // Without a sequencer the ports of our own are still listed.
        if self.out.is_none() {
            list.extend(self.out_own.iter().enumerate().map(|(i, name)| MidiPortView {
                id: format!("own:{i}"),
                name: name.clone(),
                open: None,
                own: true,
            }));
        }
        list
    }

    /// Make an input port of paw's own named `name`, kept through engine
    /// restarts.
    ///
    /// # Errors
    ///
    /// An empty name, or a name with a zero byte.
    pub(in crate::session) fn open_port(&mut self, name: &str) -> Result<()> {
        if self.own.add(name)?
            && let Some(midi) = &self.inputs
        {
            midi.open_port(name)?;
        }
        Ok(())
    }

    /// Take away the input port of paw's own named `name`. True if there
    /// was one.
    ///
    /// # Errors
    ///
    /// The thread of the input stopped.
    pub(in crate::session) fn close_port(&mut self, name: &str) -> Result<bool> {
        let removed = self.own.remove(name);
        if removed && let Some(midi) = &self.inputs {
            midi.close_port(name)?;
        }
        Ok(removed)
    }

    /// Make an output port of paw's own named `name`, kept through engine
    /// restarts.
    ///
    /// # Errors
    ///
    /// An empty name, or a name with a zero byte.
    pub(in crate::session) fn open_output(&mut self, name: &str) -> Result<()> {
        if self.out_own.add(name)?
            && let Some(out) = &self.out
        {
            out.open_port(name)?;
        }
        Ok(())
    }

    /// Take away the output port of paw's own named `name`. True if there
    /// was one.
    ///
    /// # Errors
    ///
    /// The thread of the output stopped.
    pub(in crate::session) fn close_output(&mut self, name: &str) -> Result<bool> {
        let removed = self.out_own.remove(name);
        if removed && let Some(out) = &self.out {
            out.close_port(name)?;
        }
        Ok(removed)
    }

    /// Open only the input ports matching `which`, or every port with
    /// `None`.
    ///
    /// # Errors
    ///
    /// The thread of the input stopped.
    pub(in crate::session) fn select(&mut self, which: Option<Vec<String>>) -> Result<()> {
        self.select.clone_from(&which);
        if let Some(midi) = &self.inputs {
            midi.select(which)?;
        }
        Ok(())
    }

    /// Open the ports on the null backend too, from the next engine start.
    pub(in crate::session) fn set_without_audio(&mut self, on: bool) {
        self.without_audio = on;
    }

    /// The ports for the null backend to list.
    pub(in crate::session) fn set_test_ports(&mut self, ports: Vec<String>) {
        self.test_ports = ports;
    }

    /// The ports that the null backend lists.
    pub(in crate::session) fn test_ports(&self) -> &[String] {
        &self.test_ports
    }

    /// The names of the input ports of paw's own.
    pub(in crate::session) fn own_ports(&self) -> Vec<String> {
        self.own.iter().cloned().collect()
    }

    /// Whether the ports open on the null backend too.
    pub(in crate::session) fn without_audio(&self) -> bool {
        self.without_audio
    }

    /// Keep `rules` under `name` beside the rules of the other names; none
    /// removes them. Gives the new filter when it changed, for the engine.
    ///
    /// # Errors
    ///
    /// A rule that names no control, or a value out of its range.
    pub(in crate::session) fn set_filter(&mut self, name: &str, rules: Vec<FilterRule>) -> Result<Option<MidiFilter>> {
        let rules = rules.into_iter().map(Rule::try_from).collect::<Result<Vec<_>>>()?;
        let mut filters = self.filters.clone();
        if rules.is_empty() {
            filters.remove(name);
        } else {
            filters.insert(name.to_string(), rules);
        }
        let all: BTreeSet<Rule> = filters.values().flatten().copied().collect();
        let filter = MidiFilter::try_from(all.into_iter().collect::<Vec<_>>())?;
        let changed = (filter != self.filter).then(|| filter.clone());
        (self.filters, self.filter) = (filters, filter);
        Ok(changed)
    }

    /// Whether the filter keeps `kind` from port `port` from the parts.
    pub(in crate::session) fn is_filtered(&self, port: u32, kind: &EventKind) -> bool {
        self.filter.matches(port, kind)
    }

    /// Tell `tap` of everything the input ports receive, on their thread.
    pub(in crate::session) fn set_tap(&self, tap: Box<dyn FnMut(u32, EventKind) + Send>) {
        if let Ok(mut sink) = self.sink.lock() {
            sink.tap = Some(tap);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(note: Option<u8>, cc: Option<u8>, channel: Option<u8>) -> FilterRule {
        FilterRule { port: None, channel, note, cc }
    }

    #[test]
    fn the_filter_is_the_rules_of_each_name_together_and_no_rules_remove_those_of_a_name() {
        let mut midi = MidiIo::default();
        let pad = EventKind::NoteOn { key: 36, vel: 1.0, ch: 0, attr: paw_types::Attr::NONE };
        midi.set_filter("step", vec![rule(Some(36), None, None)]).unwrap();
        midi.set_filter("learn", vec![rule(None, Some(1), Some(1))]).unwrap();
        assert!(midi.is_filtered(0, &pad), "the rule of step stays beside the rule of learn");
        midi.set_filter("step", vec![]).unwrap();
        assert!(!midi.is_filtered(0, &pad), "no rules remove those of step");
    }

    #[test]
    fn a_rule_names_one_control_in_its_range() {
        let mut midi = MidiIo::default();
        for bad in [rule(None, None, None), rule(Some(1), Some(1), None), rule(Some(128), None, None), rule(Some(1), None, Some(17))] {
            assert!(midi.set_filter("step", vec![bad.clone()]).is_err(), "{bad:?}");
        }
    }
}
