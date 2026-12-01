//! The MIDI ports of the session, in and out: the ports that are open, the
//! ports of paw's own, the choice of ports, and the filter of controls that
//! parts do not get. The glue in `session/midi_in.rs` and
//! `session/midi_out.rs` connects them to the engine.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use paw_engine::midi::{MidiInputs, MidiSink, PortInfo, port_key};
use paw_engine::midi_filter::{Control as FilterControl, MidiFilter, Rule};
use paw_engine::midi_out::{MidiOut, MidiOutputs};
use paw_types::EventKind;
use rtrb::{Consumer, Producer};
use serde::Deserialize;
use serde_json::{Value, json};

/// A control of MIDI input that parts do not get, as a script names it:
/// a key (`note`) or a controller (`cc`), from the port of that name (every
/// port without), on a `channel` from 1 to 16 (every channel without).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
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
    /// Ports of our own for other programs to send MIDI to, by name.
    own: Vec<String>,
    without_audio: bool,
    /// MIDI output, open when MIDI input is, and ports of our own for other
    /// programs to read from.
    out: Option<MidiOutputs>,
    out_own: Vec<String>,
    /// MIDI ports to list on the null backend, which opens none, so that
    /// scripts and tests can choose among them.
    test_ports: Vec<String>,
    /// The controls of MIDI input that parts do not get, by who set them
    /// (step input, learn), and all of them together as the engine has them.
    filters: BTreeMap<String, Vec<Rule>>,
    filter: MidiFilter,
}

/// A name that a port of paw's own can have.
fn port_name_ok(name: &str) -> Result<()> {
    if name.is_empty() || name.contains('\0') {
        bail!("a MIDI port needs a name");
    }
    Ok(())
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
        for name in &self.own {
            midi.open_port(name);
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
            for name in &self.out_own {
                out.open_port(name);
            }
            self.out = Some(out);
        }
        Ok(true)
    }

    /// Send the output of the engine to the open output ports.
    pub(in crate::session) fn set_output_queue(&self, queue: Consumer<MidiOut>) {
        if let Some(out) = &self.out {
            out.set_queue(queue);
        }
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
    pub(in crate::session) fn inputs_list(&self) -> Value {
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
        Value::Array(
            ports
                .into_iter()
                .map(|p| json!({ "id": p.id, "name": p.name, "open": p.open, "own": p.own }))
                .collect(),
        )
    }

    /// The output ports, and those of our own that others read from.
    pub(in crate::session) fn outputs_list(&self) -> Value {
        let ports = self.out.as_ref().map(MidiOutputs::ports).unwrap_or_default();
        let mut list: Vec<Value> = ports
            .into_iter()
            .map(|p| json!({ "id": p.id, "name": p.name, "own": p.own }))
            .collect();
        // Without a sequencer the ports of our own are still listed.
        if self.out.is_none() {
            list.extend(
                self.out_own
                    .iter()
                    .enumerate()
                    .map(|(i, name)| json!({ "id": format!("own:{i}"), "name": name, "own": true })),
            );
        }
        Value::Array(list)
    }

    /// Make an input port of paw's own named `name`, kept through engine
    /// restarts.
    ///
    /// # Errors
    ///
    /// An empty name, or a name with a zero byte.
    pub(in crate::session) fn open_port(&mut self, name: &str) -> Result<()> {
        port_name_ok(name)?;
        if !self.own.iter().any(|known| known == name) {
            self.own.push(name.to_string());
            if let Some(midi) = &self.inputs {
                midi.open_port(name);
            }
        }
        Ok(())
    }

    /// Take away the input port of paw's own named `name`. True if there
    /// was one.
    pub(in crate::session) fn close_port(&mut self, name: &str) -> bool {
        let Some(at) = self.own.iter().position(|known| known == name) else {
            return false;
        };
        self.own.remove(at);
        if let Some(midi) = &self.inputs {
            midi.close_port(name);
        }
        true
    }

    /// Make an output port of paw's own named `name`, kept through engine
    /// restarts.
    ///
    /// # Errors
    ///
    /// An empty name, or a name with a zero byte.
    pub(in crate::session) fn open_output(&mut self, name: &str) -> Result<()> {
        port_name_ok(name)?;
        if !self.out_own.iter().any(|known| known == name) {
            self.out_own.push(name.to_string());
            if let Some(out) = &self.out {
                out.open_port(name);
            }
        }
        Ok(())
    }

    /// Take away the output port of paw's own named `name`. True if there
    /// was one.
    pub(in crate::session) fn close_output(&mut self, name: &str) -> bool {
        let Some(at) = self.out_own.iter().position(|known| known == name) else {
            return false;
        };
        self.out_own.remove(at);
        if let Some(out) = &self.out {
            out.close_port(name);
        }
        true
    }

    /// Open only the input ports matching `which`, or every port with
    /// `None`.
    pub(in crate::session) fn select(&mut self, which: Option<Vec<String>>) {
        if let Some(midi) = &self.inputs {
            midi.select(which.clone());
        }
        self.select = which;
    }

    /// Open the ports on the null backend too, from the next engine start.
    pub(in crate::session) fn set_without_audio(&mut self, on: bool) {
        self.without_audio = on;
    }

    /// The ports for the null backend to list.
    pub(in crate::session) fn set_test_ports(&mut self, ports: Vec<String>) {
        self.test_ports = ports;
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
    fn the_filter_is_the_rules_of_each_name_together_and_is_given_only_when_it_changes() {
        let mut midi = MidiIo::default();
        let pad = EventKind::NoteOn { key: 36, vel: 1.0, ch: 0, attr: paw_types::Attr::NONE };
        assert!(midi.set_filter("step", vec![rule(Some(36), None, None)]).unwrap().is_some());
        assert!(midi.set_filter("learn", vec![rule(None, Some(1), Some(1))]).unwrap().is_some());
        assert!(midi.is_filtered(0, &pad));
        assert!(midi.set_filter("learn", vec![rule(None, Some(1), Some(1))]).unwrap().is_none(), "the same rules again change nothing");
        assert!(midi.set_filter("step", vec![]).unwrap().is_some(), "no rules remove those of the name");
        assert!(!midi.is_filtered(0, &pad));
    }

    #[test]
    fn a_rule_names_one_control_in_its_range() {
        let mut midi = MidiIo::default();
        for bad in [rule(None, None, None), rule(Some(1), Some(1), None), rule(Some(128), None, None), rule(Some(1), None, Some(17))] {
            assert!(midi.set_filter("step", vec![bad.clone()]).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn without_a_sequencer_the_test_ports_and_the_ports_of_our_own_are_listed() {
        let mut midi = MidiIo::default();
        midi.set_test_ports(vec!["keys".into()]);
        midi.open_port("paw in").unwrap();
        midi.open_port("paw in").unwrap();
        assert!(midi.open_port("").is_err());
        let names: Vec<(String, bool)> = match midi.inputs_list() {
            Value::Array(ports) => ports.iter().map(|p| (p["name"].as_str().unwrap_or_default().to_owned(), p["own"] == true)).collect(),
            _ => Vec::new(),
        };
        assert_eq!(names, [("keys".to_owned(), false), ("paw in".to_owned(), true)]);
        assert!(midi.close_port("paw in") && !midi.close_port("paw in"));
    }
}
