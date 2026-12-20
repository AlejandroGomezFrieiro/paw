//! MIDI input: ports, the part that hears them and live notes.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use crate::attr_map::Plan;
use crate::events::{KernelEvent as E, Nothing};
use crate::document::values::patch;
use paw_engine::midi_out::MAX_CLOCK_PORTS;
use super::*;

mod ports;
pub(crate) use ports::{FilterRule, MidiPortView};
pub(super) use ports::MidiIo;

/// The transport as Lua reads it (`paw.api.transport_get`).
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "Transport")]
#[expect(clippy::struct_excessive_bools, reason = "the fields are the transport as Lua reads it")]
pub(crate) struct TransportView {
    pub playing: bool,
    pub position: f64,
    pub tempo: f64,
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub metronome: bool,
    pub recording: bool,
    pub punch_enabled: bool,
    pub punch_start: f64,
    pub punch_end: f64,
    pub count_in: u32,
    pub counting: u32,
    pub pre_roll: u32,
    pub pre_roll_seconds: f64,
    pub click_level: f64,
    pub click_accent: bool,
    pub click_output: u32,
    /// The MIDI ports that get the song's clock.
    pub clock_out: Vec<String>,
    pub record_offset: f64,
    pub write: bool,
    /// The number of the take being recorded.
    pub take: Option<u32>,
    /// Takes that stopped and are not clips yet: each becomes clips a
    /// moment after it stops (`transport.recorded`).
    pub closing: u32,
}

impl Session {
    /// Point MIDI input at the current engine, and open the ports while there
    /// is a real audio device. The null backend leaves them closed, so that
    /// scripts and tests only hear what they inject.
    pub(super) fn connect_midi(&mut self) {
        if let Some(filter) = self.midi.connect(self.engine.handle.take_midi_input()) {
            self.engine.handle.send(Msg::SetMidiFilter(Box::new(filter)));
        }
        // The `test` backend's pretend device is as silent as the null one.
        let silent = matches!(self.engine.stream.info.backend, BackendChoice::Null | BackendChoice::Step | BackendChoice::Test);
        if self.midi.close_when_silent(silent) {
            return;
        }
        self.connect_midi_out();
        if let Err(err) = self.midi.open_inputs() {
            self.doc.warnings.push(format!("no MIDI input: {err:#}"));
        }
    }

    pub(crate) fn midi_inputs(&self) -> Vec<MidiPortView> {
        self.midi.inputs_list()
    }

    /// Make a MIDI port of this program's, for other programs to send to:
    /// they see it as `paw: <name>`, and parts choose it by `name` like
    /// any other port. It is kept through engine restarts.
    pub(crate) fn midi_open_port(&mut self, name: &str) -> Result<()> {
        self.midi.open_port(name)
    }

    /// Take away a port made by `midi_open_port`. True if there was one.
    pub(crate) fn midi_close_port(&mut self, name: &str) -> Result<bool> {
        self.midi.close_port(name)
    }

    /// Open only the MIDI ports matching `which` (ids or parts of names), or
    /// every port with `None`.
    pub(crate) fn midi_select(&mut self, which: Option<Vec<String>>) -> Result<()> {
        self.midi.select(which)
    }

    /// Open the MIDI ports on the null backend too, from the next engine
    /// start: for trying real MIDI with no sound.
    pub(crate) fn set_midi_without_audio(&mut self, on: bool) {
        self.midi.set_without_audio(on);
    }

    /// MIDI ports for the null backend to list, which opens none, so that
    /// scripts and tests can choose among them.
    pub(crate) fn set_test_ports(&mut self, ports: Vec<String>) {
        self.midi.set_test_ports(ports);
    }

    /// The controls of MIDI input that parts do not get, kept under `name`
    /// beside those that other names keep; none removes them. Scripts still
    /// hear those controls, as `midi.in` events marked `filtered`.
    pub(crate) fn set_midi_filter(&mut self, name: &str, rules: Vec<FilterRule>) -> Result<()> {
        if let Some(filter) = self.midi.set_filter(name, rules)? {
            self.engine.handle.send(Msg::SetMidiFilter(Box::new(filter)));
        }
        Ok(())
    }

    /// Deliver a message as if it came from a MIDI input port, the one
    /// named `port` or none in particular.
    pub(crate) fn midi_inject(&mut self, kind: EventKind, port: Option<&str>) {
        self.flush();
        let port = port.map_or(0, paw_engine::midi::port_key);
        self.engine.handle.send(Msg::MidiIn { port, kind });
        self.midi_event(port, kind);
    }

    /// Have `tap` told of everything the MIDI ports receive, on their thread.
    pub(crate) fn set_midi_tap(&mut self, tap: Box<dyn FnMut(u32, EventKind) + std::marker::Send>) {
        self.midi.set_tap(tap);
    }

    /// Tell scripts about a message from a MIDI port, as a `midi.in` event
    /// naming the port when it is one of those listed (`port` is its key).
    pub(crate) fn midi_event(&mut self, port: u32, kind: EventKind) {
        let mut payload = match kind {
            EventKind::NoteOn { key, vel, ch, attr } => {
                let mut payload = json!({
                    "type": "note_on", "pitch": key, "channel": ch + 1,
                    "velocity": (vel * 127.0).round(),
                });
                if let Some(attr) = NoteAttr::of(attr) {
                    payload["attr"] = json!(attr);
                }
                payload
            }
            EventKind::NoteOff { key, ch } => {
                json!({ "type": "note_off", "pitch": key, "channel": ch + 1 })
            }
            EventKind::Control { ch, .. }
            | EventKind::NoteControl { ch, .. }
            | EventKind::Program { ch, .. } => {
                // The same shape a clip keeps it in, with the channel it came on.
                let mut payload = json!(Control::from_event(0.0, kind));
                payload["channel"] = json!(ch + 1);
                payload.as_object_mut().map(|o| o.remove("start"));
                payload
            }
            EventKind::AllNotesOff => return,
        };
        let name = self.midi_inputs().into_iter().map(|p| p.name).find(|name| paw_engine::midi::port_key(name) == port);
        if let Some(name) = name {
            payload["port"] = json!(name);
        }
        if self.midi.is_filtered(port, &kind) {
            payload["filtered"] = json!(true);
        }
        self.doc.emit(E::MidiIn(payload));
    }

    /// Transport position in beats.
    pub(crate) fn position(&self) -> f64 {
        // Until the engine has carried out the last seek, its position is stale.
        if self.engine.handle.shared.seeks() != self.play.seeks {
            return self.play.seek_target;
        }
        self.engine.handle.shared.position()
    }

    /// What moves of the transport by itself, without a table: whether it
    /// plays, the position in beats, the beats left to count in, and the
    /// number of the take being recorded.
    pub(crate) fn playhead(&self) -> (bool, f64, u32, Option<u32>) {
        (self.play.playing, self.position(), self.counting(), self.rec.take_number())
    }

    /// The transport as `paw.api.transport_get` gives it: typed, so that
    /// Lua gets its table with no JSON between (a frame reads it).
    pub(crate) fn transport_view(&self) -> TransportView {
        let t = &self.transport;
        TransportView {
            playing: self.play.playing,
            position: self.position(),
            tempo: self.doc.project.tempo,
            loop_enabled: t.loop_enabled,
            loop_start: t.loop_start,
            loop_end: t.loop_end,
            metronome: t.metronome,
            recording: t.recording,
            punch_enabled: t.punch_enabled,
            punch_start: t.punch_start,
            punch_end: t.punch_end,
            count_in: t.count_in,
            counting: self.counting(),
            pre_roll: t.pre_roll,
            pre_roll_seconds: t.pre_roll_seconds,
            click_level: t.click_level,
            click_accent: t.click_accent,
            click_output: t.click_output,
            clock_out: t.clock_out.clone(),
            record_offset: self.rec.offset(),
            write: self.writing.on,
            take: self.rec.take_number(),
            closing: self.rec.closing() as u32,
        }
    }

    /// Make the changes of `patch` to the transport, in the order of their
    /// keys.
    pub(crate) fn transport_patch(&mut self, patch: TransportPatch) -> Result<()> {
        for change in patch.changes()? {
            self.transport_set(change)?;
        }
        Ok(())
    }

    /// Make one change of the transport.
    pub(crate) fn transport_set(&mut self, change: TransportChange) -> Result<()> {
        match change {
            TransportChange::Write(on) => {
                self.writing.on = on;
                self.doc.emit(E::TransportChanged(Nothing {}));
                return Ok(());
            }
            TransportChange::RecordOffset(ms) => {
                if !ms.is_finite() {
                    bail!("the recording offset is a number of milliseconds");
                }
                self.rec.set_offset(ms);
                return Ok(());
            }
            TransportChange::TouchRide(seconds) => {
                if !(0.1..=60.0).contains(&seconds) {
                    bail!("a touch ride is from 0.1 to 60 seconds, not {seconds}");
                }
                self.writing.ride = std::time::Duration::from_secs_f64(seconds);
                return Ok(());
            }
            _ => {}
        }
        let recording = matches!(change, TransportChange::Recording(_));
        change.set(&mut self.transport)?;
        // Turning recording on or off while playing punches in or out.
        if recording {
            if !self.transport.recording {
                self.close_take();
            } else if self.play.playing {
                self.start_take(None);
            }
        }
        self.send_transport();
        self.doc.emit(E::TransportChanged(Nothing {}));
        Ok(())
    }

    /// Play a note on a part right now, outside the timeline.
    pub(crate) fn live(&mut self, part: Id, event: EventKind) -> Result<()> {
        self.flush();
        let slot = self
            .engine.mirror.map()
            .part_slot(part)
            .with_context(|| format!("no part {part}"))?;
        self.engine.handle.send(Msg::Live { part: slot, event });
        Ok(())
    }

    /// Play a note on a part now, with its attribute: what the part's
    /// attribute map sends for it goes first.
    pub(crate) fn live_note(&mut self, part: Id, key: u8, vel: f32, attr: paw_types::Attr) -> Result<()> {
        let plan = self
            .doc.project
            .part(part)
            .and_then(|t| t.attr_map())
            .and_then(|m| Plan::try_from(m).ok());
        let (before, ch, keep) = match &plan {
            Some(plan) => plan.live(attr),
            None => (Vec::new(), None, true),
        };
        for event in before {
            self.live(part, event)?;
        }
        let attr = if keep { attr } else { paw_types::Attr::NONE };
        let ch = ch.unwrap_or(0);
        self.live(part, EventKind::NoteOn { key, vel, ch, attr })
    }


    /// Stop a note played with [`live_note`](Self::live_note), on every
    /// channel the part's attribute map may have sent it to.
    pub(crate) fn live_note_off(&mut self, part: Id, key: u8) -> Result<()> {
        let channels = self
            .doc.project
            .part(part)
            .and_then(|t| t.attr_map())
            .and_then(|m| Plan::try_from(m).ok())
            .map(|plan| plan.channels())
            .unwrap_or_default();
        for ch in channels {
            self.live(part, EventKind::NoteOff { key, ch })?;
        }
        self.live(part, EventKind::NoteOff { key, ch: 0 })
    }

    /// The reading of the meter of a part after its fader, or of a lane
    /// strip by its node id, as linear `(left, right)`: its peak, RMS level
    /// or momentary loudness (`paw.opt.strip_meter`).
    pub(crate) fn meter(&self, part: Id) -> (f32, f32) {
        self.strip_slot(part).map_or((0.0, 0.0), |slot| self.engine.handle.shared.meter(slot))
    }

    /// The held peak of a part after its fader, or of a lane strip by its
    /// node id, as linear `(left, right)`, whatever the meter reads.
    pub(crate) fn peak(&self, part: Id) -> (f32, f32) {
        self.strip_slot(part).map_or((0.0, 0.0), |slot| self.engine.handle.shared.peak(slot))
    }

    fn strip_slot(&self, part: Id) -> Option<paw_engine::PartSlot> {
        let map = self.engine.mirror.map();
        map.part_slot(part).or_else(|| map.node_slot(crate::model::ids::NodeId::new(part)))
    }
}

patch! {
    /// What `paw.api.transport_set` changes in the transport: each field as
    /// `transport_get` gives it, and what is left out stays.
    #[schemars(rename = "TransportChanges")]
    pub(crate) struct TransportPatch => TransportChange, "the transport has no settable field" {
        "click_accent" click_accent: bool => ClickAccent value,
        /// The click's level, from -60 to 12 dB.
        "click_level" click_level: f64 => ClickLevel value,
        /// The output channel of the click, from 1 to 64, or 0 for with the
        /// song.
        "click_output" click_output: f64 => ClickOutput value,
        /// The MIDI ports that get the song's clock, by name, up to 8.
        "clock_out" clock_out: Vec<String> => ClockOut value,
        /// Bars of count-in before a recording, 0 to 16.
        "count_in" count_in: f64 => CountIn value,
        "loop_enabled" loop_enabled: bool => LoopEnabled value,
        "loop_end" loop_end: f64 => LoopEnd value,
        "loop_start" loop_start: f64 => LoopStart value,
        "metronome" metronome: bool => Metronome value,
        /// Bars that play before the start of playback, 0 to 16.
        "pre_roll" pre_roll: f64 => PreRoll value,
        /// Seconds that play before the start of playback, 0 to 30.
        "pre_roll_seconds" pre_roll_seconds: f64 => PreRollSeconds value,
        "punch_enabled" punch_enabled: bool => PunchEnabled value,
        "punch_end" punch_end: f64 => PunchEnd value,
        "punch_start" punch_start: f64 => PunchStart value,
        /// Milliseconds that a recorded take moves to make up for the
        /// latency of the input.
        "record_offset" record_offset: f64 => RecordOffset value,
        "recording" recording: bool => Recording value,
        /// Seconds that a control in touch mode rides after its last
        /// change, from 0.1 to 60.
        "touch_ride" touch_ride: f64 => TouchRide value,
        /// Moves of the controls write automation while the song plays.
        "write" write: bool => Write value,
    }
}

/// A count of whole bars, from 0 to 16, that a script gives as a number.
/// A part of a bar is refused: it would be cut to the bar before it.
fn whole_bars(what: &str, bars: f64) -> Result<u32> {
    if !(0.0..=16.0).contains(&bars) || bars.fract() != 0.0 {
        bail!("{what} is a whole number of bars, from 0 to 16, not {bars}");
    }
    Ok(bars as u32)
}

impl TransportChange {
    /// Set this field of the transport. `Write`, `RecordOffset` and
    /// `TouchRide` belong to the session, not the transport:
    /// [`Session::transport_set`] sets them.
    fn set(self, t: &mut Transport) -> Result<()> {
        match self {
            Self::LoopEnabled(on) => t.loop_enabled = on,
            Self::LoopStart(beat) => t.loop_start = beat.max(0.0),
            Self::LoopEnd(beat) => t.loop_end = beat.max(0.0),
            Self::Metronome(on) => t.metronome = on,
            Self::Recording(on) => t.recording = on,
            Self::PunchEnabled(on) => t.punch_enabled = on,
            Self::PunchStart(beat) => t.punch_start = finite("punch_start", beat)?.max(0.0),
            Self::PunchEnd(beat) => t.punch_end = finite("punch_end", beat)?.max(0.0),
            Self::CountIn(bars) => t.count_in = whole_bars("a count-in", bars)?,
            Self::PreRoll(bars) => t.pre_roll = whole_bars("a pre-roll", bars)?,
            Self::PreRollSeconds(seconds) => {
                if !(0.0..=30.0).contains(&seconds) {
                    bail!("a pre-roll is from 0 to 30 seconds");
                }
                t.pre_roll_seconds = seconds;
            }
            Self::ClickLevel(db) => {
                if !(-60.0..=12.0).contains(&db) {
                    bail!("the click's level is from -60 to +12 dB");
                }
                t.click_level = db;
            }
            Self::ClickAccent(on) => t.click_accent = on,
            Self::ClickOutput(channel) => {
                if !(0.0..=64.0).contains(&channel) || channel.fract() != 0.0 {
                    bail!("the click's output is a channel from 1 to 64, or 0 for with the song");
                }
                t.click_output = channel as u32;
            }
            Self::ClockOut(ports) => {
                if ports.len() > MAX_CLOCK_PORTS {
                    bail!("the clock goes to {MAX_CLOCK_PORTS} MIDI ports at most, not {}", ports.len());
                }
                t.clock_out = ports;
            }
            Self::Write(_) | Self::RecordOffset(_) | Self::TouchRide(_) => unreachable!("set by the session"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod whole_bars_tests {
    use super::whole_bars;

    #[test]
    fn a_count_of_bars_is_whole_and_from_0_to_16() {
        assert_eq!(whole_bars("a count-in", 0.0).unwrap(), 0);
        assert_eq!(whole_bars("a count-in", 16.0).unwrap(), 16);
        for bad in [2.5, -1.0, 17.0, f64::NAN, f64::INFINITY] {
            let error = whole_bars("a count-in", bad).unwrap_err().to_string();
            assert!(error.starts_with("a count-in is a whole number of bars"), "{bad}: {error}");
        }
    }
}
