//! The engine and the audio device: starting, options and statistics.

use crate::events::{KernelEvent as E};
use super::*;
use crate::clock::Agenda;
use crate::model::owner::OwnerRef;
use paw_engine::QueueFull;
use std::collections::{BTreeSet, HashSet};

/// The running engine: the handle that talks to it, the ids it knows the
/// project's things by, the audio stream it plays on, and what it was
/// started with.
pub(super) struct EngineLink {
    pub handle: EngineHandle,
    /// The project as the engine plays it, and the slots of its things.
    pub mirror: Mirror,
    pub stream: Stream,
    /// Threads to process parts on, or 0 for `machine`.
    pub threads: usize,
    /// The threads of the machine, as the program counted them.
    pub machine: Threads,
    /// Devices at rest sleep through silent blocks (`paw.opt.device_sleep`).
    pub sleep: bool,
    /// The quality the built-in devices play at live
    /// (`paw.opt.quality`). Renders do not read it: they play at full
    /// quality.
    pub quality: Quality,
    /// What the meter of each strip reads (`paw.opt.strip_meter`).
    pub strip_meter: StripMeter,
    /// What the engine was last started with, to start it again with a
    /// device changed.
    pub backend: BackendOptions,
    /// The part whose costly meters each watcher watches, by the name of
    /// the watcher (`paw.api.meter_watch_set`).
    pub watches: HashMap<String, Id>,
}

impl EngineLink {
    /// Whether device `id` was active since the last look: it took a note,
    /// a controller or a program change, or it put out sound (see
    /// `Shared::was_active`).
    pub(super) fn was_active(&self, id: Id) -> bool {
        self.mirror.map().device_slots().get(&id).is_some_and(|&slot| self.handle.shared.was_active(slot))
    }
}

/// The parts of the session that a sync of the live engine reads and
/// writes, borrowed at once.
struct Split<'s> {
    world: World<'s>,
    live: &'s mut LiveDevices,
    engine: &'s mut EngineLink,
    project: &'s Project,
    events: &'s mut Vec<ModelEvent>,
}

impl Session {
    fn split(&mut self) -> Split<'_> {
        let world = World {
            registry: &self.host.registry,
            sources: &self.sounds.sources,
            audio: &mut self.sounds.audio,
            warnings: &mut self.doc.warnings,
            now: self.clock.now,
            kinds: &self.doc.split_kinds,
            modifiers: &self.doc.kinds.modifiers,
        };
        Split { world, live: &mut self.host.live, engine: &mut self.engine, project: &self.doc.project, events: &mut self.doc.events }
    }

    /// The live engine as a sync sees it.
    #[expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
    pub(super) fn live_target(&self) -> SyncTarget {
        SyncTarget {
            sample_rate: self.engine.handle.sample_rate as f32,
            offline: false,
            waker: self.engine.handle.waker(),
            bell: self.clock.bell.bell(crate::doorbell::Woken::PLUGINS),
        }
    }

    /// The context of a sync into another engine than the live one, whose
    /// live devices are `live`: an offline render, or a device made apart.
    pub(super) fn sync_ctx<'a>(&'a mut self, live: Option<&'a mut LiveDevices>, target: SyncTarget) -> SyncCtx<'a> {
        let Split { world, live: own, .. } = self.split();
        SyncCtx::new(world, live.unwrap_or(own), target)
    }

    /// Bring the live engine to the project. With `via`, bring it to
    /// `via` instead, a project that the engine plays behind the project's
    /// back: the events of that sync go nowhere.
    pub(super) fn bring_engine(&mut self, via: Option<Project>) {
        let target = self.live_target();
        let Split { world, live, engine, project, events } = self.split();
        let mut quiet = Vec::new();
        let (to, events) = match via {
            Some(via) => (via, &mut quiet),
            None => (project.clone(), events),
        };
        let mut ctx = SyncCtx::new(world, live, target);
        let EngineLink { handle, mirror, .. } = engine;
        mirror.bring(to, &mut ctx, &mut |msg| handle.send(msg), events);
    }

    /// Put `state` into device `id` of each copy of the project that the
    /// session holds: the project, the undo step it is in and the engine's
    /// copy, so that no step is made and nothing is loaded into the plugin
    /// again. Only the copies where `ours` holds for the device change.
    pub(super) fn keep_device_state(&mut self, id: Id, state: &str, ours: impl Fn(&DeviceInst) -> bool) {
        let keep = |device: &mut DeviceInst| {
            if ours(device) {
                device.state = Some(state.to_string());
            }
        };
        for copy in [&mut self.doc.project, &mut self.doc.undo.checkpoint] {
            if let Some(device) = copy.device_mut(id) {
                keep(device);
            }
        }
        self.engine.mirror.edit_device(id, keep);
    }
}

/// How late the engine's sound is, in seconds: the delay of the devices
/// (the song and the click wait for the slowest chain), the output latency
/// (as the backend measures it, else one block; none on the null backend
/// unless its test input sends the output back), and the input latency.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Delays {
    pub devices: f64,
    pub output: f64,
    pub input: f64,
}

/// The engine as Lua reads it (`paw.api.engine_get`): latencies in
/// milliseconds.
#[derive(Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "EngineInfo")]
pub(crate) struct EngineView<'a> {
    #[schemars(with = "String")]
    pub backend: &'a BackendChoice,
    pub device: &'a str,
    pub sample_rate: u32,
    pub device_id: &'a str,
    pub input_device_id: &'a str,
    pub buffer_size: u32,
    pub cpu: f32,
    /// Frames per callback as the device runs it, 0 until it has.
    pub block: u32,
    pub xruns: u32,
    pub input_device: &'a str,
    pub input_channels: u32,
    pub input_latency: f64,
    pub output_latency: f64,
    /// How far the output is behind the transport because of devices that
    /// look ahead.
    pub latency: f64,
    pub midi: bool,
    pub blocks: BlockTimes,
    pub leaked: u32,
    /// Threads parts are processed on, counting the audio thread, and
    /// what was asked for (0 leaves it to the machine).
    pub threads: u32,
    pub threads_wanted: usize,
    /// Whether devices at rest sleep through silence, and the blocks of
    /// devices run and slept through since the engine started.
    pub device_sleep: bool,
    pub device_runs: u64,
    pub device_sleeps: u64,
    /// Frames measured for loudness since the engine started, a stereo
    /// pair each: it stays still while no meter watch is open.
    pub loudness_frames: u64,
    /// Blocks in which the whole engine rested: stopped and silent.
    pub engine_rests: u64,
    /// Groups of parts shared out between threads since the engine
    /// started: one with little work runs on the audio thread alone.
    pub shared_groups: u64,
    /// What went wrong while playing, for the status line: blocks plugins
    /// did not deliver in time, MIDI events dropped, frames of the take
    /// being recorded lost to a slow disk, devices that have stopped, and
    /// decoded audio files held in memory.
    pub late_blocks: u64,
    pub midi_dropped: u64,
    pub record_dropped: u64,
    pub devices_stopped: usize,
    pub audio_files: usize,
    /// The device that went away and is waited for.
    pub lost: Option<Lost<'a>>,
}

/// The meters of a chain as Lua reads them (`paw.api.chain_meters`).
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainMeters {
    /// The latency of the chain in milliseconds.
    pub latency: f64,
    /// The linear peak of the output of each device, split and branch.
    pub peaks: HashMap<Id, f32>,
    /// The nanoseconds each device has run since the engine was made.
    pub time: HashMap<Id, u64>,
    /// The loudness of the output of each device, split and branch in
    /// LUFS: the short-term loudness of EBU R 128 (K-weighted, over about
    /// the last 3 s that played). -70 is silence.
    pub loudness: HashMap<Id, f32>,
    /// The loudness of what goes into the chain, and of what comes out.
    pub loudness_in: f32,
    pub loudness_out: f32,
    /// The seconds of sound behind the loudness, from 0 when the watch
    /// started up to 3.
    pub loudness_seconds: f32,
    /// Someone watches the loudness (`meter_watch_set`): without a watch, the
    /// engine does not measure it, and each loudness reads -70.
    pub measured: bool,
}

impl Session {
    /// Say which part the watcher `who` watches the costly meters of (its
    /// loudness and that of its devices), or with `None` that it watches
    /// none. The engine measures a part while one watcher or more watches
    /// it. The same call again changes nothing. Fails when the project has
    /// no such part.
    pub(crate) fn meter_watch_set(&mut self, who: &str, part: Option<Id>) -> Result<()> {
        if let Some(id) = part
            && self.doc.project.part(id).is_none()
        {
            bail!("no part {id}");
        }
        let before = match part {
            Some(part) => self.engine.watches.insert(who.to_owned(), part),
            None => self.engine.watches.remove(who),
        };
        if before != part {
            if let Some(old) = before {
                self.measure_if_watched(old);
            }
            if let Some(new) = part {
                self.measure_if_watched(new);
            }
        }
        Ok(())
    }

    /// End the watch of each watcher whose name starts with `prefix`, but
    /// the watchers in `keep`: their parts go on being measured without a
    /// pause.
    pub(crate) fn meter_watch_clear(&mut self, prefix: &str, keep: &[String]) {
        self.meter_watches_end(|who, _| who.starts_with(prefix) && !keep.iter().any(|k| k == who));
    }

    fn meter_watches_end(&mut self, gone: impl Fn(&str, Id) -> bool) {
        let gone: Vec<String> = self.engine.watches.iter().filter(|(w, p)| gone(w, **p)).map(|(w, _)| w.clone()).collect();
        let mut parts = BTreeSet::new();
        for who in gone {
            if let Some(part) = self.engine.watches.remove(&who) {
                parts.insert(part);
            }
        }
        for part in parts {
            self.measure_if_watched(part);
        }
    }

    /// The part that each watcher watches.
    pub(crate) fn meter_watches(&self) -> &HashMap<String, Id> {
        &self.engine.watches
    }

    fn measure_if_watched(&mut self, part: Id) {
        let on = self.engine.watches.values().any(|p| *p == part);
        self.engine.mirror.measure_loudness(part, on);
    }

    /// End the watches of the parts that the project no longer has: a
    /// watcher never measures a part that it did not name.
    pub(crate) fn meter_watches_prune(&mut self) {
        if self.engine.watches.is_empty() {
            return;
        }
        let parts: HashSet<Id> = self.doc.project.parts.iter().map(|p| p.id()).collect();
        self.meter_watches_end(|_, part| !parts.contains(&part));
    }

    /// The meters of the chain of `owner`, or `None` when the project has
    /// no such owner.
    pub(crate) fn chain_meters(&self, owner: OwnerRef) -> Option<ChainMeters> {
        let part = self.doc.project.owner(owner)?;
        let (map, shared) = (self.engine.mirror.map(), &self.engine.handle.shared);
        let mut peaks = HashMap::new();
        let mut time = HashMap::new();
        let mut loudness = HashMap::new();
        for device in part.devices() {
            if let Some(slot) = map.device_slots().get(&device.id) {
                peaks.insert(device.id, shared.device_peak(*slot));
                time.insert(device.id, shared.device_time(*slot));
                loudness.insert(device.id, shared.device_loudness(*slot));
            }
        }
        if let Some(chain) = &part.chain() {
            chain.root.each_split(&mut |split| {
                for id in std::iter::once(split.id).chain(split.branches.iter().map(|b| b.id)) {
                    if let Some((l, r)) = map.chain_peak(part.id(), id.get()) {
                        peaks.insert(id.get(), l.max(r));
                    }
                    if let Some(power) = map.chain_loudness(part.id(), id.get()) {
                        loudness.insert(id.get(), power);
                    }
                }
            });
        }
        let loudness_in = map.chain_loudness(part.id(), paw_engine::plan::INPUT_TAG).unwrap_or(paw_engine::plan::LOUDNESS_FLOOR);
        let loudness_out = map.chain_loudness(part.id(), paw_engine::plan::OUTPUT_TAG).unwrap_or(paw_engine::plan::LOUDNESS_FLOOR);
        let rate = f64::from(self.engine.stream.info.sample_rate.max(1));
        let latency = map.chain_latency(part.id()).map_or(0.0, |frames| f64::from(frames) * 1000.0 / rate);
        let loudness_seconds = map.chain_loudness_seconds(part.id());
        let measured = map.settings().measured.contains(&part.id());
        Some(ChainMeters { latency, peaks, time, loudness, loudness_in, loudness_out, loudness_seconds, measured })
    }

    /// What changes of the engine by itself, without a table: the share
    /// of its time that it is busy, the dropouts since it started, and the
    /// frames of each callback (0 until it has run).
    pub(crate) fn engine_load(&self) -> (f32, u32, u32) {
        let shared = &self.engine.handle.shared;
        (shared.cpu(), shared.xruns(), shared.period())
    }

    /// The counters of what went wrong while playing, in the order of
    /// `kernel/audio_watch.rs`: xruns, late plugin blocks, dropped MIDI
    /// events, dropped frames of the take, leaked blocks. The audio
    /// thread and the plugin hosts count them; the kernel logs them.
    pub(crate) fn audio_counters(&self) -> [u64; crate::kernel::AUDIO_COUNTERS] {
        let shared = &self.engine.handle.shared;
        [
            u64::from(shared.xruns()),
            self.host.live.values().filter_map(|l| l.controller.as_ref()).map(|c| c.late_blocks()).sum(),
            paw_engine::event::dropped(),
            self.rec.dropped(),
            u64::from(shared.leaked()),
        ]
    }

    /// Count an xrun, as the backend of a sound card does.
    #[cfg(test)]
    pub(crate) fn count_xrun(&self) {
        self.engine.handle.shared.add_xrun();
    }

    /// The backend that runs: what opened, not what was asked (`auto`
    /// opens a sound system or falls back to `null`).
    pub(crate) fn backend(&self) -> &BackendChoice {
        &self.engine.stream.info.backend
    }

    /// How late the engine's sound is: what `engine_get` shows and what a
    /// recording is moved by.
    pub(crate) fn delays(&self) -> Delays {
        let info = &self.engine.stream.info;
        let shared = &self.engine.handle.shared;
        let rate = f64::from(info.sample_rate.max(1));
        let measured = f64::from(shared.output_latency());
        let output = if measured > 0.0 || info.backend.is_null() {
            measured
        } else {
            f64::from(if info.buffer_size > 0 { info.buffer_size } else { shared.period() }) / rate
        };
        Delays { devices: f64::from(self.engine.mirror.map().latency()) / rate, output, input: f64::from(shared.input_latency()) }
    }

    /// The engine as `paw.api.engine_get` gives it: typed, so that Lua gets
    /// its table with no JSON between (the status line reads it each frame).
    pub(crate) fn engine_view(&self) -> EngineView<'_> {
        let info: &StreamInfo = &self.engine.stream.info;
        let shared = &self.engine.handle.shared;
        let (device_runs, device_sleeps) = shared.device_blocks();
        let delays = self.delays();
        EngineView {
            backend: &info.backend,
            device: &info.device,
            sample_rate: info.sample_rate,
            device_id: &info.device_id,
            input_device_id: &info.input_device_id,
            buffer_size: info.buffer_size,
            cpu: shared.cpu(),
            block: shared.period(),
            xruns: shared.xruns(),
            input_device: &info.input_device,
            input_channels: info.input_channels,
            input_latency: delays.input * 1000.0,
            output_latency: delays.output * 1000.0,
            latency: delays.devices * 1000.0,
            midi: self.midi.is_open(),
            blocks: BlockTimes::new(&shared.blocks.summary(), info.sample_rate),
            leaked: shared.leaked(),
            threads: shared.threads(),
            threads_wanted: self.engine.threads,
            device_sleep: self.engine.sleep,
            device_runs,
            device_sleeps,
            loudness_frames: shared.loudness_frames(),
            engine_rests: shared.engine_rests(),
            shared_groups: shared.shared_groups(),
            late_blocks: self.host.live.values().filter_map(|l| l.controller.as_ref()).map(|c| c.late_blocks()).sum(),
            midi_dropped: paw_engine::event::dropped(),
            record_dropped: self.rec.dropped(),
            devices_stopped: self.host.live.values().filter(|l| l.stopped.is_some()).count(),
            audio_files: self.sounds.audio.len(),
            lost: self.audio_lost(),
        }
    }

    /// [`Session::engine_view`] as JSON, for the events that carry it.
    pub(crate) fn engine_info(&self) -> Value {
        serde_json::to_value(self.engine_view()).unwrap_or(Value::Null)
    }

    /// Process parts on this many threads, counting the audio thread, or
    /// with 0 on as many as the machine has cores. Parts that do not feed
    /// each other are then processed side by side; the sound is the same.
    pub(crate) fn set_threads(&mut self, threads: usize) -> Result<()> {
        if threads > MAX_THREADS {
            bail!(
                "{threads} threads are too many: use up to {MAX_THREADS}, or 0 to leave it to the machine"
            );
        }
        self.engine.threads = threads;
        self.send_settings();
        Ok(())
    }

    /// Worker threads for an engine: for the live one, or with `threads`
    /// for a render that asks for a number of its own.
    pub(crate) fn pool(&self, threads: Option<usize>) -> Option<Box<Pool>> {
        let threads = match threads.unwrap_or(self.engine.threads) {
            0 => self.engine.machine.engine,
            threads => threads.min(MAX_THREADS),
        };
        (threads > 1).then(|| Box::new(Pool::new(threads)))
    }

    /// Move the messages that wait in the engine's outbox into its queue,
    /// and warn the user once when the audio thread stopped taking them.
    /// On the stepped backend a full queue is no fault: the blocks of the
    /// next turns empty it.
    pub(super) fn flush_engine_outbox(&mut self) {
        self.engine.handle.flush_outbox();
        if let Some(stall @ QueueFull::Stalled { .. }) = self.engine.handle.take_stall() {
            self.doc.warnings.push(stall.to_string());
        }
    }

    /// A look on each frame while messages wait in the engine's outbox, so
    /// that they reach the engine also when nothing else wakes the loop.
    pub(super) fn engine_outbox_agenda(&self) -> Agenda {
        let tick = (self.engine.handle.waiting() > 0).then_some(super::upkeep::FRAME);
        Agenda { tick, ..Agenda::default() }
    }

    /// Give the live engine the settings that the user chose: its worker
    /// threads, the sleep of devices at rest, the quality and the strip meter. A new engine
    /// starts without them.
    pub(super) fn send_settings(&mut self) {
        let pool = self.pool(None);
        self.engine.handle.send(Msg::SetPool(pool));
        self.engine.handle.send(Msg::SetSleep(self.engine.sleep));
        self.engine.handle.send(Msg::SetQuality(self.engine.quality));
        self.engine.handle.send(Msg::SetStripMeter(self.engine.strip_meter));
    }

    /// Whether devices at rest (a reverb whose tail has died away, a synth
    /// with no note sounding) sleep through silent blocks, which saves the
    /// processor their work. The sound is the same either way.
    pub(crate) fn set_sleep(&mut self, sleep: bool) {
        self.engine.sleep = sleep;
        self.engine.handle.send(Msg::SetSleep(sleep));
    }

    /// The quality the built-in devices play at live. Edit quality lowers
    /// their costly settings, such as the oversampling of a saturation.
    /// A render makes an engine of its own, which plays at full quality.
    pub(crate) fn set_quality(&mut self, quality: Quality) {
        self.engine.quality = quality;
        self.engine.handle.send(Msg::SetQuality(quality));
    }

    /// What the meter of each strip reads: its peak, its RMS level or its
    /// momentary loudness.
    pub(crate) fn set_strip_meter(&mut self, mode: StripMeter) {
        self.engine.strip_meter = mode;
        self.engine.handle.send(Msg::SetStripMeter(mode));
    }

    /// Whether devices at rest sleep, for a render that does not say.
    pub(crate) fn sleep(&self) -> bool {
        self.engine.sleep
    }

    /// The devices the system offers, and which are open.
    pub(crate) fn audio_devices(&self) -> Result<AudioDevices<'_>> {
        let list = backend::list_devices(&self.engine.backend)?;
        let info = &self.engine.stream.info;
        Ok(AudioDevices {
            backend: list.backend.to_string(),
            outputs: list.outputs,
            inputs: list.inputs,
            output: &info.device,
            input: &info.input_device,
            output_id: &info.device_id,
            input_id: &info.input_device_id,
            buffer_size: info.buffer_size,
            backends: backend::backends(),
            sample_rate: info.sample_rate,
            rates: backend::RATES,
        })
    }

    /// Open other devices: `output` and `input` by name, id or part of a
    /// name, `"default"` for the system's; `buffer` in frames, 0 to leave
    /// it to the device. What is not given stays as it is. A name that
    /// matches nothing is an error and changes nothing. The choice is
    /// remembered in [`device_file`](Self::device_file) for the next run.
    pub(crate) fn audio_use(
        &mut self,
        output: Option<String>,
        input: Option<String>,
        buffer: Option<u32>,
        choice: AudioChoice,
    ) -> Result<()> {
        let mut opts = self.engine.backend.clone();
        if opts.backend == BackendChoice::Auto && !self.engine.stream.info.backend.is_null() {
            // Keep to the backend that opened, rather than trying them all again.
            opts.backend = self.engine.stream.info.backend.clone();
        }
        if let Some(word) = choice.backend.filter(|b| !b.is_empty()) {
            if !backend::backends().contains(&word) {
                bail!(
                    "no sound system `{word}`; there are: {}",
                    backend::backends().join(", ")
                );
            }
            let backend = BackendChoice::from(word.as_str());
            // Another system names its devices otherwise: start from its defaults.
            if backend != opts.backend {
                opts.output_device = None;
                opts.input_device = None;
            }
            opts.backend = backend;
        }
        if let Some(rate) = choice.rate {
            opts.sample_rate = (rate > 0).then_some(rate);
        }
        let list = backend::list_devices(&opts)?;
        let pick = |wanted: String,
                    devices: &[backend::AudioDevice],
                    what: &str|
         -> Result<Option<String>> {
            if wanted.is_empty() || wanted == "default" {
                return Ok(None);
            }
            match backend::find_device(devices, &wanted) {
                Some(device) => Ok(Some(device.name.clone())),
                None => {
                    let names: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
                    bail!(
                        "no {what} device matches `{wanted}`; there {}",
                        if names.is_empty() {
                            "are none".to_string()
                        } else {
                            format!("are: {}", names.join(", "))
                        }
                    )
                }
            }
        };
        if let Some(wanted) = output {
            opts.output_device = pick(wanted, &list.outputs, "output")?;
        }
        if let Some(wanted) = input {
            opts.input_device = pick(wanted, &list.inputs, "input")?;
            opts.input = true;
        }
        if let Some(frames) = buffer {
            opts.buffer_size = (frames > 0).then_some(frames);
        }
        self.engine_restart(&opts)?;
        if let Some(path) = &self.places.device_file
            && !self.engine.stream.info.backend.is_null()
        {
            let remembered = crate::audio::Remembered {
                output: opts.output_device.clone(),
                input: opts.input_device.clone(),
                buffer: opts.buffer_size,
                backend: (opts.backend != BackendChoice::Auto).then(|| opts.backend.to_string()),
                rate: opts.sample_rate,
            };
            if let Err(err) = crate::audio::save(path, &remembered) {
                self.doc.warnings
                    .push(format!("the devices could not be remembered: {err:#}"));
            }
        }
        Ok(())
    }

    /// Peak level of each input channel of the device, as linear gain.
    pub(crate) fn input_levels(&self) -> Vec<f32> {
        (0..self.engine.stream.info.input_channels as usize)
            .map(|ch| self.engine.handle.shared.input_meter(ch))
            .collect()
    }

    /// The level at the input channels `channels` of the input device, 0
    /// to 1: the loudest of them, 0 for a channel that the device does not
    /// have.
    pub(crate) fn input_level(&self, channels: crate::model::InputChannels) -> f32 {
        let shared = &self.engine.handle.shared;
        let have = self.engine.stream.info.input_channels;
        (channels.first..channels.first.saturating_add(channels.count))
            .filter(|&ch| u32::from(ch) < have)
            .map(|ch| shared.input_meter(usize::from(ch)))
            .fold(0.0, f32::max)
    }

    /// The short name of the input device for a part head, `input` for a
    /// device with no name, none when the engine has no input channel.
    pub(crate) fn input_device_short(&self) -> Option<String> {
        let info = &self.engine.stream.info;
        let (name, channels) = (&info.input_device, info.input_channels);
        (channels > 0).then(|| short_device_name(name).unwrap_or_else(|| "input".to_owned()))
    }

    /// What a part takes in, in a few words: `UR22mkII · 1/2` for the audio
    /// channels `input`, `MIDI · Keystation · ch 1` for MIDI from one port.
    /// None for a part that takes nothing in particular: no audio, and MIDI
    /// from every port.
    pub(crate) fn input_label(&self, input: Option<&str>, midi: Option<&crate::model::MidiInput>) -> Option<String> {
        if let Some(input) = input {
            let device = self.input_device_short();
            return Some(format!("{} · {input}", device.as_deref().unwrap_or("no input")));
        }
        let midi = midi?;
        let port = midi
            .port
            .as_deref()
            .and_then(|port| {
                let name = port.split_once(':').map_or(port, |(_, name)| name.trim_start());
                short_device_name(if name.is_empty() { port } else { name })
            })
            .unwrap_or_else(|| "all ports".to_owned());
        Some(match midi.channel {
            Some(channel) => format!("MIDI · {port} · ch {channel}"),
            None => format!("MIDI · {port}"),
        })
    }

    /// Audio blocks the engine has finished since it started, or, with a
    /// device, the blocks that device has run (not slept through). `None`
    /// for a device the engine does not have.
    pub(crate) fn blocks(&self, device: Option<Id>) -> Option<u64> {
        let shared = &self.engine.handle.shared;
        match device {
            None => Some(shared.processed()),
            Some(id) => self.engine.mirror.map().device_slots().get(&id).map(|&slot| shared.device_processed(slot)),
        }
    }

    /// Forget the processing times recorded so far.
    pub(crate) fn engine_reset_stats(&self) {
        self.engine.handle.shared.blocks.reset();
    }

    /// Play a part from a sound file for now, as if it were frozen (see
    /// [`crate::model::freeze`]), or live again with `None`. The project is not
    /// changed: nothing is saved or undone, and renders play it live. A
    /// part that is gone can be let go too.
    pub(crate) fn hold(&mut self, part: Id, file: Option<PathBuf>) -> Result<()> {
        match file {
            Some(_) if part == self.doc.project.master.id() || self.doc.project.part(part).is_none() => {
                bail!("no part {part} to hold");
            }
            Some(file) => self.engine.mirror.settings_mut().held_files.insert(part, file),
            None => self.engine.mirror.settings_mut().held_files.remove(&part),
        };
        self.doc.dirty = true;
        self.flush();
        Ok(())
    }

    /// The parts held by [`hold`](Self::hold).
    pub(crate) fn held(&self) -> Vec<Id> {
        let mut out: Vec<Id> = self.engine.mirror.map().settings().held_files.keys().copied().collect();
        out.sort_unstable();
        out
    }

    /// The part that plays MIDI input while no part is armed, as if it
    /// were monitored, or none. The project does not change.
    pub(crate) fn set_follow(&mut self, part: Option<Id>) {
        self.set_follows(Follow { selected: part, ..self.engine.mirror.map().settings().follow });
    }

    /// The part that plays MIDI input as if it were monitored, also while
    /// another part is armed, in place of [`set_follow`](Self::set_follow)'s
    /// part; or none. The project does not change.
    pub(crate) fn set_follow_always(&mut self, part: Option<Id>) {
        self.set_follows(Follow { always: part, ..self.engine.mirror.map().settings().follow });
    }

    fn set_follows(&mut self, follow: Follow) {
        if self.engine.mirror.map().settings().follow == follow {
            return;
        }
        self.engine.mirror.settings_mut().follow = follow;
        self.doc.dirty = true;
        self.flush();
    }

    /// Whether the part `part` is silent in the mix that plays: muted, or
    /// left quiet by a solo elsewhere.
    pub(crate) fn silent(&self, part: Id) -> bool {
        self.engine.mirror.map().silent(part)
    }

    /// Let only these parts be heard for now, with what they pass through
    /// (as a solo would, without the project's solos changing), or every
    /// part again with `None`.
    pub(crate) fn set_audible(&mut self, parts: Option<Vec<Id>>) {
        self.engine.mirror.settings_mut().audible = parts.map(|ids| ids.into_iter().collect());
        self.doc.dirty = true;
        self.flush();
    }

    /// Stop the audio backend and start another one, rebuilding the engine
    /// from the project.
    pub(crate) fn engine_restart(&mut self, opts: &BackendOptions) -> Result<()> {
        self.capture_states();
        let position = self.position();
        let was_playing = self.play.playing;
        self.stop();
        let (handle, stream) = start_engine(opts)?;
        self.engine.backend = opts.clone();
        // Assigning drops the old stream, which stops the old engine.
        self.engine.stream = stream;
        self.engine.handle = handle;
        self.steps_restart();
        self.takes_let_go(position);
        self.send_settings();
        self.host.live.clear();
        self.play.seeks = 0;
        self.engine.mirror.restart(self.loads.on);
        let dropped = self.loads.keep(|_| false);
        self.doc.dirty = true;
        self.doc.warnings.extend(self.engine.stream.info.warning.clone());
        self.connect_midi();
        self.engine.handle.send(Msg::SetTempo(self.doc.project.tempo));
        self.send_transport();
        let events = std::mem::take(&mut self.doc.events);
        self.flush();
        self.doc.events = events;
        self.say_dropped(dropped);
        self.seek(position);
        if was_playing {
            self.play();
        }
        let info = self.engine_info();
        self.doc.emit(E::EngineStarted(info));
        Ok(())
    }
}

/// More threads than this are not started, whatever is asked for.
const MAX_THREADS: usize = 64;

/// How many threads the session works on. The program counts them on the
/// machine once at its start ([`Threads::of_the_machine`]). A test gives
/// fixed counts, so that what it checks does not change with the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threads {
    /// The threads of an engine when no number is asked for
    /// (`paw.opt.threads` is 0). 1 processes on the audio thread alone.
    pub engine: usize,
    /// The bakes of stretched and shifted clips that run on threads at once.
    pub bakes: usize,
}

impl Threads {
    /// One engine thread per core, counting cores and not the hardware
    /// threads on them, and no more than 16. One bake for each four
    /// hardware threads, and from 1 to 4.
    pub fn of_the_machine() -> Self {
        let usable = std::thread::available_parallelism().map_or(1, |n| n.get());
        Self {
            engine: physical_cores().unwrap_or(usable).min(usable).clamp(1, 16),
            bakes: (usable / 4).clamp(1, 4),
        }
    }

    /// The counts of the tests: more than one of each, so that the pool of
    /// the engine and two bakes at once are in what a test runs.
    #[cfg(test)]
    pub(crate) const FIXED: Self = Self { engine: 2, bakes: 2 };
}

/// How many cores the machine has, where the system says.
fn physical_cores() -> Option<usize> {
    let mut cores = std::collections::HashSet::new();
    for entry in std::fs::read_dir("/sys/devices/system/cpu").ok()?.flatten() {
        let topology = entry.path().join("topology");
        let read = |name: &str| std::fs::read_to_string(topology.join(name)).ok();
        if let (Some(package), Some(core)) = (read("physical_package_id"), read("core_id")) {
            cores.insert((package, core));
        }
    }
    (!cores.is_empty()).then_some(cores.len())
}

pub(super) fn start_engine(opts: &BackendOptions) -> Result<(EngineHandle, Stream)> {
    if let Some(rate) = opts.sample_rate {
        check_sample_rate(rate)?;
    }
    if let Some(size) = opts.buffer_size
        && !(16..=16384).contains(&size)
    {
        bail!("a buffer of {size} frames is not supported: use 16 to 16384");
    }
    let opened = backend::open(opts)?;
    check_sample_rate(opened.sample_rate())?;
    let (engine, mut handle) = Engine::new(f64::from(opened.sample_rate()))?;
    let stream = opened.start(engine)?;
    if stream.is_stepped() {
        handle.set_patience(Patience::NoWait);
    }
    Ok((handle, stream))
}

/// Sample rates an engine or a render can run at.
pub(crate) fn check_sample_rate(rate: u32) -> Result<()> {
    if !(8000..=384_000).contains(&rate) {
        bail!("a sample rate of {rate} Hz is not supported: use 8000 to 384000");
    }
    Ok(())
}

/// The audio devices that the system offers, and what is open
/// (`paw.api.audio_devices`). The ids are empty when the system's default
/// is open. `backends` are the sound systems there are, and `sample_rate`
/// the rate that runs.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct AudioDevices<'a> {
    backend: String,
    outputs: Vec<backend::AudioDevice>,
    inputs: Vec<backend::AudioDevice>,
    output: &'a str,
    input: &'a str,
    output_id: &'a str,
    input_id: &'a str,
    buffer_size: u32,
    backends: Vec<String>,
    sample_rate: u32,
    rates: [u32; 5],
}

/// Processing times per engine callback, in milliseconds.
#[derive(Clone, Copy, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "BlockStats")]
pub(crate) struct BlockTimes {
    pub count: u64,
    pub mean: f64,
    pub max: f64,
    pub p50: f64,
    pub p99: f64,
    pub p999: f64,
    /// The time one callback of the average size may take in real time.
    pub budget: f64,
}

impl BlockTimes {
    pub(crate) fn new(s: &paw_engine::BlockSummary, sample_rate: u32) -> Self {
        let ms = |ns: f64| ns / 1e6;
        let per_call = |n: u64| if s.count > 0 { n as f64 / s.count as f64 } else { 0.0 };
        Self {
            count: s.count,
            mean: ms(per_call(s.total_ns)),
            max: ms(s.max_ns as f64),
            p50: ms(s.quantile_ns(0.5)),
            p99: ms(s.quantile_ns(0.99)),
            p999: ms(s.quantile_ns(0.999)),
            budget: per_call(s.frames) * 1000.0 / sample_rate.max(1) as f64,
        }
    }
}

/// [`BlockTimes`] as JSON.
pub(crate) fn block_json(s: &paw_engine::BlockSummary, sample_rate: u32) -> Value {
    serde_json::to_value(BlockTimes::new(s, sample_rate)).unwrap_or(Value::Null)
}

/// The name of a device, made short enough for a part head: the name of
/// the maker goes when a model number follows it, and a number at the end
/// goes too. `Steinberg UR22mkII 0` gives `UR22mkII`. A name longer than 18
/// bytes ends in `…`. None for no name, or `none`.
pub(crate) fn short_device_name(name: &str) -> Option<String> {
    if name.is_empty() || name == "none" {
        return None;
    }
    let mut words: Vec<&str> = name.split_whitespace().collect();
    if words.len() > 1 && words.last().is_some_and(|word| word.bytes().all(|b| b.is_ascii_digit())) {
        words.pop();
    }
    let model = |word: &str| word.bytes().any(|b| b.is_ascii_alphabetic()) && word.bytes().any(|b| b.is_ascii_digit());
    if words.len() > 1 && model(words[1]) && !words[0].bytes().any(|b| b.is_ascii_digit()) {
        words.remove(0);
    }
    let short = words.join(" ");
    if short.len() <= 18 {
        return Some(short);
    }
    let mut cut = 17;
    while !short.is_char_boundary(cut) {
        cut -= 1;
    }
    Some(format!("{}…", &short[..cut]))
}

#[cfg(test)]
mod short_name_tests {
    use super::short_device_name;

    #[test]
    fn a_device_name_is_made_short_for_a_head() {
        let names = [
            ("Steinberg UR22mkII 0", Some("UR22mkII")),
            ("Bose NC 700 HP", Some("Bose NC 700 HP")),
            ("Built-in Audio Analog Stereo", Some("Built-in Audio An…")),
            ("UR22 2", Some("UR22")),
            ("", None),
            ("none", None),
        ];
        for (name, short) in names {
            assert_eq!(short_device_name(name).as_deref(), short, "the short name of {name:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::backend::BackendChoice;
    use paw_engine::{Patience, Registry};

    use super::*;

    #[test]
    fn a_stalled_engine_warns_the_user_once() {
        let mut session = Session::for_test(BackendChoice::Step, Registry::with_builtins());
        session.engine.handle.set_patience(Patience::Bounded(std::time::Duration::ZERO));
        while session.engine.handle.try_send(Msg::Stop).is_ok() {}

        session.set_sleep(false);
        session.flush_engine_outbox();
        session.flush_engine_outbox();

        assert_eq!(
            session.doc.warnings,
            ["the audio engine took no changes for 0.0 s: paw keeps them and sends them when the engine takes them again"]
        );
        assert_eq!(session.engine.handle.waiting(), 1, "the change waits for the engine");
    }

    #[test]
    fn the_session_asks_for_the_frame_tick_only_while_messages_wait() {
        let mut session = Session::for_test(BackendChoice::Step, Registry::with_builtins());
        session.engine.handle.set_patience(Patience::NoWait);
        assert_eq!(session.engine_outbox_agenda().tick, None, "nothing waits");

        while session.engine.handle.try_send(Msg::Stop).is_ok() {}
        session.engine.handle.send(Msg::Stop);
        assert_eq!(session.engine_outbox_agenda().tick, Some(crate::session::upkeep::FRAME), "a message waits");

        session.engine.stream.run_to(std::time::Duration::from_secs(1));
        session.flush_engine_outbox();
        assert_eq!(session.engine_outbox_agenda().tick, None, "the outbox is empty again");
    }
}
