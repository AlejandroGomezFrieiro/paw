//! Losing the audio device, and getting it back.
//!
//! When the device goes away (a USB interface unplugged, its server gone),
//! the transport stops, a take being recorded is closed and kept, the
//! engine goes on without sound on the null backend (so editing, saving and
//! rendering carry on), and `audio.lost` says which device it was. Every few
//! seconds the device is looked for; once it is back it is opened again
//! with the same settings (`audio.restored`). MIDI ports that go away and
//! come back are told of too (`midi.lost`, `midi.returned`); the parts that
//! chose one take it again by its name.

use crate::events::{AudioLost, AudioRestored, KernelEvent as E, MidiPort};
use std::time::Duration;

use anyhow::Result;

mod devices;
pub(crate) use devices::Lost;
pub(super) use devices::Watch;
use devices::{Tried, wanted_again, without_sound};

use super::Session;

impl Session {
    /// Look after the device and the MIDI ports: called from `idle`.
    pub(super) fn watch_devices(&mut self) {
        let now = self.clock.now;
        if !self.watch.look(now) {
            return;
        }
        // Another device was opened meanwhile: nothing to wait for.
        if self.watch.is_gone() && !self.engine.stream.info.backend.is_null() {
            self.watch.forget_gone();
        }
        if !self.watch.is_gone()
            && let Some(why) = self.engine.stream.lost.why()
        {
            self.device_lost(why);
        }
        if self.watch.retry_due(now)
            && let Err(err) = self.audio_reconnect()
        {
            let why = format!("could not open the audio device again: {err:#}");
            if self.watch.is_news(&why) {
                self.doc.warnings.push(why);
            }
        }
        self.watch_ports();
    }

    /// Whether [`watch_devices`](Self::watch_devices) has anything to watch.
    pub(super) fn watching(&self) -> bool {
        !self.engine.stream.info.backend.is_null()
            || self.watch.is_gone()
            || self.midi.has_ports()
    }

    fn device_lost(&mut self, why: String) {
        let info = self.engine.stream.info.clone();
        let recording = self.rec.is_recording();
        self.stop();
        let wanted = wanted_again(&self.engine.backend, &info);
        let null = without_sound(info.sample_rate, wanted.buffer_size);
        if let Err(err) = self.engine_restart(&null) {
            self.doc.warnings
                .push(format!("could not go on without the device: {err:#}"));
        }
        // The engine it runs on now is not the one the program was told to use.
        self.engine.backend = wanted.clone();
        let auto = self.watch.device_lost(&info, wanted, self.clock.now);
        let device = self.watch.gone_name().unwrap_or_default().to_owned();
        self.doc.emit(E::AudioLost(AudioLost { device, reason: why, recording, auto }));
    }

    /// Try to open the device that went away again: returns whether it is
    /// open. Does nothing (and returns true) when no device has gone.
    pub(crate) fn audio_reconnect(&mut self) -> Result<bool> {
        let (wanted, name) = match self.watch.try_again(self.clock.now) {
            Tried::NoneGone => return Ok(true),
            Tried::NotBack => return Ok(false),
            Tried::Back { wanted, name } => (wanted, name),
        };
        match self.engine_restart(&wanted) {
            Ok(())
                if !self.engine.stream.info.backend.is_null()
                    || wanted.backend.is_null() =>
            {
                self.watch.forget_gone();
                let engine = self.engine_info();
                self.doc.emit(E::AudioRestored(AudioRestored { device: name, engine }));
                Ok(true)
            }
            outcome => {
                // Not as it was: go on without sound, and keep looking.
                let null = without_sound(self.engine.stream.info.sample_rate, wanted.buffer_size);
                if (!self.engine.stream.info.backend.is_null() || outcome.is_err())
                    && let Err(err) = self.engine_restart(&null)
                {
                    self.doc.warnings.push(format!("could not go on without the device: {err:#}"));
                }
                self.engine.backend = wanted;
                outcome.map(|_| false)
            }
        }
    }

    /// Reopen the device by itself when it comes back (on by default), and
    /// how often to look for it.
    pub(crate) fn set_audio_watch(&mut self, auto: Option<bool>, period: Option<Duration>) {
        self.watch.set(auto, period, self.clock.now);
    }

    /// The device that went away and is being waited for, if one has.
    pub(crate) fn audio_lost(&self) -> Option<Lost<'_>> {
        self.watch.lost()
    }

    /// Tell of MIDI ports that went away, and of those that came back.
    fn watch_ports(&mut self) {
        let midi = &self.midi;
        let changes = self.watch.ports(|| {
            midi.inputs_list().into_iter().filter(|p| !p.own).map(|p| p.name).collect()
        });
        let parts = |session: &Session, port: &str| -> Vec<String> {
            let key = paw_engine::midi::port_key(port);
            session
                .doc.project
                .parts
                .iter()
                .filter(|t| {
                    t.recording_lanes()
                        .filter_map(|lane| lane.midi_input()?.port.as_deref())
                        .any(|p| paw_engine::midi::port_key(p) == key)
                })
                .map(|t| t.name.clone())
                .collect()
        };
        for port in changes.gone {
            let parts = parts(self, &port);
            self.doc.emit(E::MidiLost(MidiPort { port, parts }));
        }
        for port in changes.back {
            let parts = parts(self, &port);
            self.doc.emit(E::MidiReturned(MidiPort { port, parts }));
        }
    }
}
