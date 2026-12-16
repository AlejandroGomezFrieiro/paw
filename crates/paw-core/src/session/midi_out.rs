//! MIDI output: a part sends what it plays to a port (see
//! `paw_engine::midi_out`), and ports of our own that other programs read.

use anyhow::Result;

use super::Session;

impl Session {
    /// Start sending MIDI to the ports, from the current engine.
    pub(super) fn connect_midi_out(&mut self) {
        match self.midi.open_outputs() {
            Ok(true) => match self.midi.output_queue() {
                Ok(Some(queue)) => self.engine.handle.set_midi_output(queue),
                Ok(None) => {}
                Err(err) => self.doc.warnings.push(format!("no MIDI output: {err:#}")),
            },
            Ok(false) => {}
            Err(err) => self.doc.warnings.push(format!("no MIDI output: {err:#}")),
        }
    }

    /// The ports MIDI can be sent to, and ours that others read from.
    pub(crate) fn midi_outputs(&self) -> Vec<super::MidiPortView> {
        self.midi.outputs_list()
    }

    /// Make a MIDI port of this program's for other programs to read from:
    /// they see it as `paw out: <name>`, and parts send to it by `name`.
    /// It is kept through engine restarts.
    pub(crate) fn midi_open_output(&mut self, name: &str) -> Result<()> {
        self.midi.open_output(name)
    }

    /// Take away a port made by `midi_open_output`. True if there was one.
    pub(crate) fn midi_close_output(&mut self, name: &str) -> Result<bool> {
        self.midi.close_output(name)
    }
}
